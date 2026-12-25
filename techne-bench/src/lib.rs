//! Banco generico di Code Mode (K3, D50): un compito è un catalogo, un testo dell'utente, un backend
//! deterministico e oracoli meccanici; un modo (nativo, codice per lingua, ibrido) lo esegue con un
//! provider qualunque e produce una [`Trace`], che [`grade`] giudica senza LLM. Nessun concetto di un
//! cliente: Athena entra solo come catalogo e compiti. `appworld` è l'adattatore facoltativo di K3.8.

pub mod appworld;
#[cfg(feature = "appworld")]
pub mod appworld_http;
mod corpus;
mod errors;
mod ext;
mod fake;
mod metrics;
mod openai;
mod paired;
mod oracle;
mod provider;
mod recupero;
mod ricerca;
mod router;
mod runner;
mod scripted;
pub mod serie;
mod task;

pub use corpus::{FAMILIES, family};
pub use ext::{NoExt, SessionExt};
pub use fake::{FakeBackend, FakeCase, FakeRule};
pub use errors::{compact as compact_errors, error_class, errors_in};
pub use metrics::{Aggregate, CaseRun, Prices, aggregate, pass_hat_k, redundant_calls};
pub use paired::{Paired, mcnemar_exact, paired};
#[cfg(feature = "live")]
pub use openai::OpenAiClient;
pub use openai::{build_body, parse_response};
pub use oracle::{Verdict, grade};
pub use provider::{ChatMessage, ChatRequest, ChatResponse, LlmProvider, ProviderError, ToolCallRequest, Usage};
pub use recupero::{RecallRow, recall_table, recall_rows};
pub use ricerca::{SEARCH_CASES, SearchCase, check_search_cases, search_problems};
pub use router::{ORACLE_MODE, oracle_runs};
pub use runner::{lang_name, run_task, run_task_ext, run_task_with};
pub use scripted::FakeProvider;
pub use task::{Mode, SolutionCall, NumberOracle, Oracle, Split, Task, TaskError, Trace, TracedCall};

#[cfg(test)]
mod errors_tests;
#[cfg(test)]
mod paired_tests;
#[cfg(test)]
mod recupero_tests;
#[cfg(test)]
mod runner_tests;
#[cfg(test)]
mod serie_tests;
