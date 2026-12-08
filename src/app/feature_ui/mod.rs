//! Painéis (egui) das funcionalidades: componentes Fritzing, caixa e impressão.
//! A lógica de cada uma fica em `features/` (sem egui); aqui só a interface.

mod enclosure;
mod fritzing;
mod printing;

#[cfg(test)]
mod fritzing_tests;
