// Калькулятор и единицы: ответ над всеми группами. Считает свой разбор из calc.rs шелла (без eval, без
// сторонних программ); «=» в начале — считать всегда. Enter копирует ответ; в память выбора не пишется.

use super::{Act, Group, Hit, Query, SearchProvider};

pub struct Calc;

pub fn answer(raw: &str) -> Option<String> {
    let q = raw.trim();
    let body = q.trim_start_matches('=');
    if let Some(s) = crate::units::convert(body) {
        return Some(s);
    }
    if !crate::calc::looks_like(q) {
        return None;
    }
    crate::calc::eval(q).map(crate::calc::format)
}

impl SearchProvider for Calc {
    fn group(&self) -> Group {
        Group::Calc
    }

    fn query(&self, q: &Query) -> Vec<Hit> {
        let Some(a) = answer(q.raw) else { return vec![] };
        let mut h = Hit::new("", Group::Calc, format!("= {a}"), Act::Copy(a));
        h.sub = crate::tf!("Enter — скопировать", "Enter to copy", "Enter para copiar");
        h.icon = "calc".into();
        h.score = 2000;
        h.private = true;
        vec![h]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(q: &str) -> Option<String> {
        Calc.query(&Query::new(q)).into_iter().next().map(|h| h.title)
    }

    #[test]
    fn sums_and_precedence() {
        assert_eq!(a("2+2*3").as_deref(), Some("= 8"));
        assert_eq!(a("(1+2)*3").as_deref(), Some("= 9"));
        assert_eq!(a("=sqrt(16)").as_deref(), Some("= 4"));
        assert_eq!(a("10/4").as_deref(), Some("= 2.5"));
        assert_eq!(a("2^10").as_deref(), Some("= 1024"));
    }

    #[test]
    fn a_program_name_with_digits_is_not_a_sum() {
        assert_eq!(a("7zip"), None);
        assert_eq!(a("2048"), None);
        assert_eq!(a("firefox"), None);
    }

    #[test]
    fn mistakes_give_nothing_not_a_crash() {
        assert_eq!(a("1/0"), None);
        assert_eq!(a("(1+2"), None);
        assert_eq!(a("=1++"), None);
        assert_eq!(a(&"(".repeat(5000)), None);
        assert_eq!(a(&format!("1{}", "+1".repeat(500))), None);
    }

    #[test]
    fn units_convert() {
        assert!(a("5 km in miles").is_some());
    }

    #[test]
    fn the_answer_is_copied_and_never_remembered() {
        let h = &Calc.query(&Query::new("1+1"))[0];
        assert_eq!(h.act, Act::Copy("2".into()));
        assert!(h.private);
        assert!(h.score > 1500);
    }
}
