//! [`DomainPolicy`] applicata a un cliente: contatori, orologio e verdetto su ogni chiamata. Lo stesso [`Access`]
//! serve alle chiamate dirette ([`Access::decide`]), ai programmi ([`crate::Gate::guarded`]) e all'approvazione di
//! una proposta ([`Access::authorize`]), così i tetti si contano una volta sola.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Decision, DomainPolicy, Effect, EffectTrust, Level, RateLimits, SealedProposal, ToolSpec};

/// Secondi dall'epoca, dati dal cliente: il core non ha orologio.
pub type NowFn = Arc<dyn Fn() -> u64 + Send + Sync>;

const MINUTE: u64 = 60;
const DAY: u64 = 86_400;

/// Istanti (secondi) delle chiamate e delle scritture ancora dentro la finestra.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Usage {
    pub calls: VecDeque<u64>,
    pub writes: VecDeque<u64>,
}

/// Cliente → dominio → uso.
pub type MeterState = BTreeMap<String, BTreeMap<String, Usage>>;

/// Contatori condivisi fra esecuzioni. Il cliente salva [`Meter::snapshot`] e lo ripassa a [`Meter::new`]:
/// senza, il tetto giornaliero riparte da zero a ogni avvio.
#[derive(Debug, Default)]
pub struct Meter {
    state: Mutex<MeterState>,
}

/// Se c'è posto in `seen` per un istante in più entro `window`. Un orologio tornato indietro non libera posti.
fn room(seen: &mut VecDeque<u64>, max: Option<u32>, window: u64, now: u64) -> bool {
    seen.retain(|t| now.saturating_sub(*t) < window);
    max.is_none_or(|m| seen.len() < m as usize)
}

impl Meter {
    pub fn new(state: MeterState) -> Self {
        Meter { state: Mutex::new(state) }
    }

    fn lock(&self) -> MutexGuard<'_, MeterState> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn snapshot(&self) -> MeterState {
        self.lock().clone()
    }

    /// Conta una chiamata e/o una scrittura se entrambe stanno nei tetti; altrimenti non conta nulla.
    fn take(&self, client: &str, domain: &str, limits: RateLimits, now: u64, call: bool, write: bool) -> Result<(), String> {
        let mut state = self.lock();
        let u = state.entry(client.to_string()).or_default().entry(domain.to_string()).or_default();
        if call && !room(&mut u.calls, limits.calls_per_minute, MINUTE, now) {
            return Err(format!("superato il tetto di {} chiamate al minuto per «{domain}»", limits.calls_per_minute.unwrap_or(0)));
        }
        if write && !room(&mut u.writes, limits.writes_per_day, DAY, now) {
            return Err(format!("superato il tetto di {} scritture al giorno per «{domain}»", limits.writes_per_day.unwrap_or(0)));
        }
        if call && limits.calls_per_minute.is_some() {
            u.calls.push_back(now);
        }
        if write && limits.writes_per_day.is_some() {
            u.writes.push_back(now);
        }
        Ok(())
    }
}

pub struct Access {
    policy: DomainPolicy,
    client: String,
    meter: Arc<Meter>,
    now: NowFn,
}

impl Access {
    pub fn new(policy: DomainPolicy, client: impl Into<String>, meter: Arc<Meter>, now: NowFn) -> Self {
        Access { policy, client: client.into(), meter, now }
    }

    pub fn policy(&self) -> &DomainPolicy {
        &self.policy
    }

    /// Effetto di `spec` dentro un programma; `None` = non chiamabile. Mai [`Effect::Write`].
    pub fn program_effect(&self, spec: &ToolSpec) -> Option<Effect> {
        match (self.policy.verdict(spec), spec.effect) {
            (Decision::Deny(_), _) => None,
            (Decision::Run, Effect::Read) => Some(Effect::Read),
            _ => Some(Effect::Propose),
        }
    }

    /// Le spec che un programma può chiamare, con l'effetto che avranno: da qui indice e firme.
    pub fn effective_specs(&self, specs: &[ToolSpec]) -> Vec<ToolSpec> {
        let effective = |s: &ToolSpec| {
            let effect = self.program_effect(s)?;
            // Un effetto declassato non è più verificato: chi ripassa queste spec a un gate non deve eseguire la scrittura.
            let effect_trust = if effect == s.effect { s.effect_trust } else { EffectTrust::Declared };
            Some(ToolSpec { effect, effect_trust, ..s.clone() })
        };
        specs.iter().filter_map(effective).collect()
    }

    fn judge(&self, spec: &ToolSpec, args: &Value, in_program: bool) -> Decision {
        let decision = match self.policy.verdict(spec) {
            Decision::Run if in_program && spec.effect != Effect::Read => Decision::Propose,
            d => d,
        };
        if let Decision::Deny(_) = decision {
            return decision;
        }
        if let Some(why) = self.policy.refusal(spec, args) {
            return Decision::Deny(why);
        }
        let write = decision == Decision::Run && spec.effect != Effect::Read;
        match self.meter.take(&self.client, &spec.module, self.policy.limits(&spec.module), (self.now)(), true, write) {
            Ok(()) => decision,
            Err(why) => Decision::Deny(why),
        }
    }

    /// Una chiamata diretta (tool calling nativo). Conta nei tetti: va eseguita solo se torna [`Decision::Run`].
    pub fn decide(&self, spec: &ToolSpec, args: &Value) -> Decision {
        self.judge(spec, args, false)
    }

    /// Una chiamata dentro un programma: come [`Access::decide`], ma una scrittura non torna mai [`Decision::Run`].
    pub fn decide_in_program(&self, spec: &ToolSpec, args: &Value) -> Decision {
        self.judge(spec, args, true)
    }

    /// Da chiamare dopo l'approvazione e subito prima di applicare: sigillo integro, politica di adesso, tetto di
    /// scritture (che consuma). Non sa se la proposta è già stata applicata né se il mondo è cambiato: lo rivalida
    /// il cliente.
    pub fn authorize(&self, proposal: &SealedProposal, spec: &ToolSpec) -> Result<(), String> {
        if !proposal.intact() {
            return Err("la proposta non corrisponde al suo hash".into());
        }
        if spec.name != proposal.proposal.tool || spec.effect == Effect::Read {
            return Err(format!("«{}» non è lo strumento della proposta", spec.name));
        }
        if let Decision::Deny(why) = self.policy.verdict(spec) {
            return Err(why);
        }
        if self.policy.level(&spec.module) < Level::Propose {
            return Err(format!("scritture spente in «{}»", spec.module));
        }
        if let Some(why) = self.policy.refusal(spec, &proposal.proposal.args) {
            return Err(why);
        }
        self.meter.take(&self.client, &spec.module, self.policy.limits(&spec.module), (self.now)(), false, true)
    }
}
