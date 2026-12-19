//! Coda dei comandi in attesa dell'interfaccia (REQ-380): limitata, con una scadenza assoluta per ogni comando. Un
//! comando scaduto non si consegna più, così non si esegue dopo che chi l'ha mandato ha già avuto l'errore.
use super::wire::Request;
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

/// Comandi in attesa al massimo: oltre si risponde subito con un errore.
pub const MAX_WAITING: usize = 32;

/// Comando consegnato all'interfaccia.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub id: u64,
    pub request: Request,
    /// Dopo questo istante il comando non si esegue più.
    pub deadline: Instant,
}

/// `T` è chi aspetta la risposta.
pub struct Queue<T> {
    next: u64,
    /// Comandi non ancora presi dall'interfaccia, in ordine di arrivo.
    fresh: Vec<(Item, Instant)>,
    waiting: HashMap<u64, (T, Instant)>,
}

impl<T> Default for Queue<T> {
    fn default() -> Self {
        Queue { next: 0, fresh: Vec::new(), waiting: HashMap::new() }
    }
}

impl<T> Queue<T> {
    /// Aggiunge un comando che vale fino a `now + life`; `None` se la coda è piena.
    pub fn push(&mut self, request: Request, reply: T, now: Instant, life: Duration) -> Option<u64> {
        self.expire(now);
        if self.waiting.len() >= MAX_WAITING {
            return None;
        }
        self.next += 1;
        let deadline = now + life;
        self.fresh.push((Item { id: self.next, request, deadline }, deadline));
        self.waiting.insert(self.next, (reply, deadline));
        Some(self.next)
    }

    /// Comandi da eseguire, solo quelli non scaduti.
    pub fn take(&mut self, now: Instant) -> Vec<Item> {
        self.take_alive(now, |_| true)
    }

    /// Come `take`, senza i comandi di chi ha smesso di aspettare (`alive` falso), che si dimenticano.
    pub fn take_alive(&mut self, now: Instant, alive: impl Fn(&T) -> bool) -> Vec<Item> {
        self.expire(now);
        let gone: Vec<u64> = self.waiting.iter().filter(|(_, (t, _))| !alive(t)).map(|(id, _)| *id).collect();
        for id in gone {
            self.forget(id);
        }
        self.fresh.drain(..).map(|(i, _)| i).collect()
    }

    /// Chi aspetta la risposta del comando `id`, se c'è ancora.
    pub fn answer(&mut self, id: u64) -> Option<T> {
        self.waiting.remove(&id).map(|(t, _)| t)
    }

    /// Toglie un comando, per esempio quando chi aspetta ha smesso di aspettare.
    pub fn forget(&mut self, id: u64) {
        self.waiting.remove(&id);
        self.fresh.retain(|(i, _)| i.id != id);
    }

    fn expire(&mut self, now: Instant) {
        self.fresh.retain(|(_, d)| *d > now);
        self.waiting.retain(|_, (_, d)| *d > now);
    }

    pub fn len(&self) -> usize {
        self.waiting.len()
    }

    pub fn is_empty(&self) -> bool {
        self.waiting.is_empty()
    }
}
