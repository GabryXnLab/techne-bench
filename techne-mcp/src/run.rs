//! Un programma sul registro: lo stesso gate, la stessa policy e gli stessi limiti per `esegui` e per i
//! lavori lunghi. Blocca il thread: va chiamato da `spawn_blocking`.

use std::sync::Arc;

use techne_core::{Access, Executor, Gate, Limits, RunOutcome, SealedProposal, StopFn, ToolBackend};
use tokio::runtime::Handle;

use crate::backend::RegistryBackend;
use crate::registry::Registry;
use crate::upstream::Upstream;

pub(crate) struct Run {
    pub exec: Box<dyn Executor>,
    pub registry: Arc<Registry>,
    pub upstreams: Arc<Vec<Upstream>>,
    pub limits: Limits,
    pub handle: Handle,
    /// Con una politica per dominio nessuna scrittura arriva al backend: diventa una proposta sigillata.
    pub access: Option<Arc<Access>>,
}

impl Run {
    /// `wrap` riceve il backend del registro prima che entri nel gate.
    pub fn execute(self, program: &str, stop: StopFn, wrap: impl FnOnce(RegistryBackend) -> Box<dyn ToolBackend>) -> RunOutcome {
        self.execute_sealed(program, stop, wrap).0
    }

    /// Come [`Run::execute`], con le proposte sigillate se c'è una politica per dominio.
    pub fn execute_sealed(
        self,
        program: &str,
        stop: StopFn,
        wrap: impl FnOnce(RegistryBackend) -> Box<dyn ToolBackend>,
    ) -> (RunOutcome, Option<Vec<SealedProposal>>) {
        let guarded = self.access.is_some();
        let callable = match &self.access {
            Some(a) => a.effective_specs(self.registry.specs()),
            None => self.registry.effective_specs(),
        };
        let vfs = techne_sigs::module_vfs(self.exec.lang(), &callable);
        let backend = wrap(RegistryBackend::new(self.registry.clone(), self.upstreams, self.handle));
        let gate = match self.access {
            Some(access) => Gate::guarded(backend, self.registry.specs(), access, vfs, self.limits, stop),
            None => Gate::new(backend, self.registry.policy(), vfs, self.limits, stop),
        };
        let outcome = self.exec.execute(program, &gate, &self.limits);
        (outcome, guarded.then(|| gate.take_sealed()))
    }
}
