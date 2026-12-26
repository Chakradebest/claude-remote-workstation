//! One thing at a time that takes a while: with progress, a stop button and a record.

use crate::{assess, bluetooth, inventory, net, store, website, wifi};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub const STOPPED: &str = "Stopped";

pub struct Job {
    pub stop: AtomicBool,
    view: Mutex<View>,
}
#[derive(Serialize, Clone, Debug)]
pub struct View {
    pub id: String,
    pub kind: Kind,
    pub target: String,
    /// "running", "done", "stopped" or "failed".
    pub state: &'static str,
    pub percent: u32,
    pub text: String,
    pub record: Option<String>,
}
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Wifi,
    Bluetooth,
    Network,
    Inventory,
    Website,
}
#[derive(Deserialize)]
pub struct Order {
    pub kind: Kind,
    #[serde(default)]
    pub assessment: Option<String>,
    #[serde(default)]
    pub target: String,
}

impl Job {
    pub fn progress(&self, percent: u32, text: &str) {
        let mut view = self.view.lock().unwrap();
        (view.percent, view.text) = (percent, text.into());
    }
    /// Called between steps, so that Stop works within moments.
    pub fn check(&self) -> Result<(), String> {
        if self.stop.load(Ordering::SeqCst) { Err(STOPPED.into()) } else { Ok(()) }
    }
    pub fn view(&self) -> View {
        self.view.lock().unwrap().clone()
    }
    #[cfg(test)]
    pub fn test() -> Self {
        Self::new(Kind::Network, "")
    }
    fn new(kind: Kind, target: &str) -> Self {
        Self { stop: AtomicBool::new(false), view: Mutex::new(View { id: store::new_id(), kind, target: target.into(), state: "running", percent: 0, text: "Starting".into(), record: None }) }
    }
}

#[derive(Default)]
pub struct Jobs(Mutex<Option<Arc<Job>>>);

impl Jobs {
    pub fn current(&self) -> Option<Arc<Job>> {
        self.0.lock().unwrap().clone()
    }
    pub fn is_running(&self) -> bool {
        self.current().is_some_and(|job| job.view().state == "running")
    }

    pub fn start(&self, store: &Arc<store::Store>, order: Order) -> Result<View, String> {
        let mut current = self.0.lock().unwrap();
        if current.as_ref().is_some_and(|job| job.view().state == "running") {
            return Err("Something else is running. Stop it first, or wait until it is done.".into());
        }
        // Anything that contacts other systems needs an assessment that allows exactly this.
        let scope = match order.kind {
            Kind::Inventory | Kind::Website => {
                let id = order.assessment.as_deref().ok_or("Choose an assessment first. It says what you are allowed to check.")?;
                let assessment = store.assessment(id).ok_or("This assessment doesn't exist any more.")?;
                assess::allow(&assessment, order.kind, &order.target, store::now())?;
                Some(assessment)
            }
            _ => order.assessment.as_deref().and_then(|id| store.assessment(id)),
        };
        let job = Arc::new(Job::new(order.kind, &order.target));
        *current = Some(job.clone());
        store.log(&format!("started {:?}{}{}", order.kind, if order.target.is_empty() { String::new() } else { format!(" of {}", order.target) }, scope.as_ref().map(|s| format!(" for assessment {}", s.name)).unwrap_or_default()));
        let (store, running) = (store.clone(), job.clone());
        std::thread::spawn(move || {
            let work = || -> Result<Value, String> {
                match order.kind {
                    Kind::Wifi => wifi::scan(&running),
                    Kind::Bluetooth => bluetooth::scan(&running),
                    Kind::Network => net::check(&running),
                    Kind::Inventory => inventory::scan(&running, scope.as_ref().unwrap(), &order.target),
                    Kind::Website => website::check(&running, scope.as_ref().unwrap(), &order.target),
                }
            };
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).unwrap_or_else(|_| Err("This check ended unexpectedly.".into()));
            let record = result.as_ref().ok().map(|data| store.keep(order.kind, &order.target, scope.as_ref().map(|s| s.id.clone()), data));
            let mut view = running.view.lock().unwrap();
            match (&result, record) {
                (Ok(_), Some(Ok(id))) => (view.state, view.percent, view.text, view.record) = ("done", 100, "Done".into(), Some(id)),
                (Ok(_), Some(Err(e))) => (view.state, view.text) = ("failed", format!("The result couldn't be saved. {e}")),
                (Err(e), _) if e == STOPPED => (view.state, view.text) = ("stopped", STOPPED.into()),
                (Err(e), _) => (view.state, view.text) = ("failed", e.clone()),
                (Ok(_), None) => unreachable!(),
            }
            store.log(&format!("{:?} {}", order.kind, view.state));
        });
        Ok(job.view())
    }
}
