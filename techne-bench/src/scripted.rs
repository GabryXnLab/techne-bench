//! Provider finto deterministico per `--fake`: esegue la soluzione di riferimento del compito. Verifica che
//! oracoli, backend e runner siano coerenti prima di spendere token veri.

use std::collections::HashMap;

use serde_json::{Value, json};
use techne_core::Lang;

use crate::provider::{ChatMessage, ChatRequest, ChatResponse, LlmProvider, ProviderError, ToolCallRequest, Usage};
use crate::runner::{CERCA, ESEGUI, FIRME};
use crate::serie::{ANNOTA, NOTE, SALVA};
use crate::task::{SolutionCall, Task};

pub struct FakeProvider {
    /// Per testo dell'utente: il provider non vede l'id del compito.
    by_user: HashMap<String, (Vec<SolutionCall>, String)>,
    lang: Lang,
}

impl FakeProvider {
    /// `lang` è la lingua dei programmi nei modi a codice. Due compiti con lo stesso testo devono avere
    /// la stessa soluzione.
    pub fn new(tasks: &[Task], lang: Lang) -> Result<Self, String> {
        let mut by_user: HashMap<String, (Vec<SolutionCall>, String)> = HashMap::new();
        for t in tasks {
            let v = (t.solution.clone(), t.answer.clone());
            if let Some(old) = by_user.insert(t.user.clone(), v.clone())
                && old != v
            {
                return Err(format!("compito «{}»: stesso testo di un altro con soluzione diversa", t.id));
            }
        }
        Ok(FakeProvider { by_user, lang })
    }
}

/// `v` come letterale della lingua (Rhai: mappe `#{}` e `()`; Python: `True`/`None`; TS: JSON).
fn literal(lang: Lang, v: &Value) -> String {
    match v {
        Value::Null => match lang {
            Lang::Rhai => "()".into(),
            Lang::Python => "None".into(),
            Lang::TypeScript => "null".into(),
        },
        Value::Bool(b) => match lang {
            Lang::Python => if *b { "True" } else { "False" }.into(),
            _ => b.to_string(),
        },
        Value::Array(a) => format!("[{}]", a.iter().map(|x| literal(lang, x)).collect::<Vec<_>>().join(", ")),
        Value::Object(m) => {
            let items: Vec<String> = m.iter().map(|(k, x)| format!("{}: {}", Value::String(k.clone()), literal(lang, x))).collect();
            let open = if lang == Lang::Rhai { "#{" } else { "{" };
            format!("{open}{}}}", items.join(", "))
        }
        _ => v.to_string(),
    }
}

/// Un programma che fa le chiamate della soluzione in ordine.
pub fn program(lang: Lang, calls: &[SolutionCall]) -> String {
    let mut out = String::new();
    for (i, c) in calls.iter().enumerate() {
        let args = literal(lang, &c.args);
        let line = match lang {
            Lang::Rhai => format!("let r{i} = {}({args});\n", c.tool),
            Lang::Python => format!("r{i} = {}({args})\n", c.tool),
            Lang::TypeScript => format!("const r{i} = {}({args});\n", c.tool),
        };
        out.push_str(&line);
    }
    out.push_str(match lang {
        Lang::TypeScript => "console.log(\"fatto\");\n",
        _ => "print(\"fatto\");\n",
    });
    out
}

impl LlmProvider for FakeProvider {
    fn chat(&self, req: &ChatRequest) -> Result<ChatResponse, ProviderError> {
        let user = req.messages.iter().find_map(|m| if let ChatMessage::User { content } = m { Some(content.as_str()) } else { None });
        let (solution, answer) =
            user.and_then(|u| self.by_user.get(u)).ok_or_else(|| ProviderError::Http("testo dell'utente sconosciuto al provider finto".into()))?;
        let turns_done = req.messages.iter().filter(|m| matches!(m, ChatMessage::Assistant { .. })).count();
        let search = req.tools.iter().any(|t| t["name"] == CERCA);
        let only_code = req.tools.iter().all(|t| matches!(t["name"].as_str(), Some(FIRME | ESEGUI | CERCA | SALVA | ANNOTA | NOTE)));
        let tool_calls = if solution.is_empty() || turns_done > usize::from(search) {
            Vec::new()
        } else if search && turns_done == 0 {
            vec![ToolCallRequest { id: "c0".into(), name: CERCA.into(), args: json!({"query": user.unwrap_or_default()}) }]
        } else if only_code {
            vec![ToolCallRequest { id: "c0".into(), name: ESEGUI.into(), args: json!({"programma": program(self.lang, solution)}) }]
        } else {
            solution.iter().enumerate().map(|(i, c)| ToolCallRequest { id: format!("c{i}"), name: c.tool.clone(), args: c.args.clone() }).collect()
        };
        let content = if tool_calls.is_empty() { answer.clone() } else { String::new() };
        let chars: usize = req.messages.iter().map(|m| serde_json::to_string(m).map_or(0, |s| s.len())).sum();
        let usage = Usage { prompt_tokens: (chars / 4) as u32, completion_tokens: (content.len() / 4) as u32, cache_hit_tokens: 0 };
        Ok(ChatResponse { content, tool_calls, usage, latency_ms: 0 })
    }
}
