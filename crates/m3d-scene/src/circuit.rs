//! Redes elétricas de referência: preservam quais terminais estão ligados.
//! Linhas retas são ligações lógicas, não trajetórias físicas de cabos.
use crate::mold::PlacedMold;
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Terminal {
    pub instance: String,
    pub connector: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Net {
    pub terminals: Vec<Terminal>,
}

impl Terminal {
    pub fn position(&self, molds: &[PlacedMold]) -> Option<Vec3> {
        let m = molds
            .iter()
            .find(|m| m.instance == self.instance && m.visible)?;
        let p = m.comp.pins.iter().find(|p| p.id == self.connector);
        let local = p
            .map(|p| Vec3::new(p.x, m.comp.size.y, p.z))
            .unwrap_or(Vec3::new(
                m.comp.size.x / 2.0,
                m.comp.size.y,
                m.comp.size.z / 2.0,
            ));
        Some(m.to_world(local))
    }
}

pub fn segments(nets: &[Net], molds: &[PlacedMold]) -> Vec<[Vec3; 2]> {
    let mut out = vec![];
    for n in nets {
        let points: Vec<_> = n
            .terminals
            .iter()
            .filter_map(|t| t.position(molds))
            .collect();
        if let Some(&first) = points.first() {
            out.extend(points.iter().skip(1).map(|&p| [first, p]));
        }
    }
    out
}

/// As pontas de um fio pertencem à mesma rede, mas dois pinos de um componente
/// não são unidos implicitamente. Ligações repetidas entre vistas são deduplicadas.
pub fn from_document(doc: &roxmltree::Document<'_>, molds: &[PlacedMold]) -> Vec<Net> {
    let mut graph: BTreeMap<Terminal, BTreeSet<Terminal>> = BTreeMap::new();
    let mut link = |a: Terminal, b: Terminal| {
        graph.entry(a.clone()).or_default().insert(b.clone());
        graph.entry(b).or_default().insert(a);
    };
    for inst in doc.descendants().filter(|n| n.has_tag_name("instance")) {
        let Some(id) = inst.attribute("modelIndex") else {
            continue;
        };
        if inst.attribute("moduleIdRef") == Some("WireModuleID") {
            link(
                Terminal {
                    instance: id.into(),
                    connector: "connector0".into(),
                },
                Terminal {
                    instance: id.into(),
                    connector: "connector1".into(),
                },
            );
        }
        for c in inst.descendants().filter(|n| n.has_tag_name("connector")) {
            let Some(cid) = c.attribute("connectorId") else {
                continue;
            };
            for to in c.descendants().filter(|n| n.has_tag_name("connect")) {
                if let (Some(i), Some(p)) =
                    (to.attribute("modelIndex"), to.attribute("connectorId"))
                {
                    link(
                        Terminal {
                            instance: id.into(),
                            connector: cid.into(),
                        },
                        Terminal {
                            instance: i.into(),
                            connector: p.into(),
                        },
                    );
                }
            }
        }
    }
    // Barramentos internos declarados no FZP (ex.: filas de protoboard).
    for inst in doc.descendants().filter(|n| n.has_tag_name("instance")) {
        let Some(m) = molds
            .iter()
            .find(|m| Some(m.instance.as_str()) == inst.attribute("modelIndex"))
        else {
            continue;
        };
        for bus in &m.comp.buses {
            for pair in bus.windows(2) {
                link(
                    Terminal {
                        instance: m.instance.clone(),
                        connector: pair[0].clone(),
                    },
                    Terminal {
                        instance: m.instance.clone(),
                        connector: pair[1].clone(),
                    },
                );
            }
        }
    }
    let mut visited = BTreeSet::new();
    let mut out = vec![];
    for start in graph.keys() {
        if visited.contains(start) {
            continue;
        }
        let mut stack = vec![start.clone()];
        let mut terminals = vec![];
        while let Some(t) = stack.pop() {
            if !visited.insert(t.clone()) {
                continue;
            }
            if molds
                .iter()
                .any(|m| !m.instance.is_empty() && m.instance == t.instance)
            {
                terminals.push(t.clone());
            }
            if let Some(next) = graph.get(&t) {
                stack.extend(next.iter().cloned());
            }
        }
        terminals.sort();
        if terminals.len() > 1 {
            out.push(Net { terminals });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mold::custom_component;

    #[test]
    fn fios_em_cadeia_e_ramos_preservam_redes_separadas() {
        let doc = roxmltree::Document::parse(r#"<module><instances>
          <instance moduleIdRef="Part" modelIndex="1"><connector connectorId="a"><connect modelIndex="8" connectorId="connector0"/></connector>
            <connector connectorId="b"><connect modelIndex="2" connectorId="b"/></connector></instance>
          <instance moduleIdRef="WireModuleID" modelIndex="8"><connector connectorId="connector1"><connect modelIndex="9" connectorId="connector0"/></connector></instance>
          <instance moduleIdRef="WireModuleID" modelIndex="9"><connector connectorId="connector1"><connect modelIndex="2" connectorId="a"/><connect modelIndex="3" connectorId="a"/></connector></instance>
        </instances></module>"#).unwrap();
        let molds: Vec<_> = (1..=3)
            .map(|i| {
                let mut m = PlacedMold::new(custom_component("P", Vec3::ONE));
                m.instance = i.to_string();
                m
            })
            .collect();
        let nets = from_document(&doc, &molds);
        assert_eq!(nets.len(), 2);
        assert_eq!(nets.iter().map(|n| n.terminals.len()).sum::<usize>(), 5);
        assert!(nets.iter().any(|n| n.terminals.len() == 3));
        let mut moved = molds.clone();
        moved[0].pos.x = 10.0;
        assert_ne!(segments(&nets, &molds), segments(&nets, &moved));
    }
}
