//! Intervalli annidati e ricerca di quelli che contengono un punto senza scorrerli tutti (REQ-591): ambiti delle
//! dichiarazioni e delle variabili locali, nomi dei tag Razor. Con migliaia di occorrenze in un file scorrerli tutti per
//! ognuna renderebbe la ricerca degli utilizzi quadratica.
use super::syntax::NONE;

/// Intervalli `[inizio, fine)` con un valore. Se sono annidati, cioè due intervalli o non si toccano o uno contiene
/// l'altro, la ricerca parte dall'ultimo che inizia prima del punto e risale ai suoi contenitori; altrimenti, per
/// esempio in un file scritto a metà, li scorre tutti e il risultato è lo stesso.
#[derive(Default)]
pub(crate) struct Nest {
    items: Vec<Item>,
    nested: bool,
}

struct Item {
    s: u32,
    e: u32,
    value: u32,
    /// Intervallo più piccolo che lo contiene, `NONE` se nessuno.
    parent: u32,
}

impl Nest {
    pub fn new(spans: impl IntoIterator<Item = (u32, u32, u32)>) -> Nest {
        let mut items: Vec<Item> = spans.into_iter().filter(|&(s, e, _)| s < e).map(|(s, e, value)| Item { s, e, value, parent: NONE }).collect();
        items.sort_by_key(|x| (x.s, std::cmp::Reverse(x.e)));
        let mut open: Vec<u32> = vec![];
        let mut nested = true;
        for k in 0..items.len() {
            while open.last().is_some_and(|&o| items[o as usize].e <= items[k].s) {
                open.pop();
            }
            if let Some(&o) = open.last() {
                nested &= items[o as usize].e >= items[k].e;
                items[k].parent = o;
            }
            open.push(k as u32);
        }
        Nest { items, nested }
    }

    /// Valori degli intervalli che contengono `i`, in un ordine qualsiasi.
    pub fn at(&self, i: u32) -> Vec<u32> {
        if !self.nested {
            return self.items.iter().filter(|x| x.s <= i && i < x.e).map(|x| x.value).collect();
        }
        let mut out = vec![];
        let mut k = match self.items.partition_point(|x| x.s <= i) {
            0 => NONE,
            n => n as u32 - 1,
        };
        while k != NONE {
            let x = &self.items[k as usize];
            if i < x.e {
                out.push(x.value);
            }
            k = x.parent;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Stesso risultato della scansione di tutti gli intervalli, annidati o no.
    #[test]
    fn same_as_scanning_all() {
        let cases: [&[(u32, u32)]; 4] = [
            &[(0, 100), (5, 20), (6, 9), (9, 15), (20, 30), (40, 100), (40, 50), (60, 61)],
            &[(0, 10), (0, 10), (2, 2), (3, 4)],
            &[(0, 10), (5, 15), (12, 20)],
            &[(10, 20), (0, 5), (30, 40), (31, 39), (31, 32)],
        ];
        for spans in cases {
            let nest = Nest::new(spans.iter().enumerate().map(|(k, &(s, e))| (s, e, k as u32)));
            for i in 0..110 {
                let mut got = nest.at(i);
                got.sort_unstable();
                let want: Vec<u32> = spans.iter().enumerate().filter(|&(_, &(s, e))| s <= i && i < e).map(|(k, _)| k as u32).collect();
                assert_eq!(got, want, "{spans:?} in {i}");
            }
        }
    }
}
