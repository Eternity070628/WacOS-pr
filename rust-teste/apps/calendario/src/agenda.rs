//! Agrupe os índices uma vez por quadro. Datas são intervalos locais
//! [início, próxima meia-noite), inclusive em dias de 23 ou 25 horas.

use super::{day_start, from_min, to_min, App, Ev, RemItem, DIA};
use std::ops::Range;

pub(super) fn boundaries(first: i64, count: usize) -> Vec<i64> {
    let mut local = from_min(first);
    local.wHour = 12;
    let noon = to_min(&local);
    (0..=count).map(|i| day_start(noon + i as i64 * DIA)).collect()
}

/// Duração em dias civis, sem arredondar diferenças entre instantes locais.
pub(super) fn month_lengths(year: u16) -> [i32; 12] {
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
}

fn span(days: &[i64], start: i64, end: i64) -> Range<usize> {
    let n = days.len() - 1;
    if start >= days[n] || end.max(start.saturating_add(1)) <= days[0] {
        return 0..0;
    }
    let lo = days.partition_point(|&d| d <= start).saturating_sub(1);
    let hi = days[..n].partition_point(|&d| d < end.max(start + 1));
    lo..hi
}

fn visible<'a>(days: &'a [i64], app: &'a App) -> impl Iterator<Item = (usize, Range<usize>)> + 'a {
    app.ev.iter().enumerate().filter_map(move |(i, e)| {
        let r = span(days, e.start, e.end);
        if r.is_empty() || app.cals.iter().find(|c| c.id == e.cal).is_some_and(|c| !c.on) {
            return None;
        }
        Some((i, r))
    })
}

#[derive(Default)]
pub(super) struct Day {
    pub events: Vec<usize>,
    pub reminders: Vec<usize>,
}

pub(super) fn group(days: &[i64], app: &App, rems: &[RemItem]) -> Vec<Day> {
    let mut out: Vec<Day> = (1..days.len()).map(|_| Day::default()).collect();
    for (i, range) in visible(days, app) {
        for d in range {
            out[d].events.push(i);
        }
    }
    for (i, r) in rems.iter().enumerate() {
        for d in span(days, r.due, r.due) {
            out[d].reminders.push(i);
        }
    }
    out
}

pub(super) fn sort_month(group: &mut [Day], events: &[Ev]) {
    for day in group {
        day.events.sort_unstable_by_key(|&i| (!events[i].all_day, events[i].start, i));
    }
}

// A vista anual só precisa saber se há algum evento. Marque as duas
// extremidades em vez de repetir um evento comprido em centenas de células.
pub(super) fn occupied(days: &[i64], app: &App) -> Vec<bool> {
    let mut delta = vec![0isize; days.len()];
    for (_, r) in visible(days, app) {
        delta[r.start] += 1;
        delta[r.end] -= 1;
    }
    delta.pop();
    let mut active = 0;
    delta
        .into_iter()
        .map(|d| {
            active += d;
            active > 0
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Cal;

    #[test]
    fn ano_civil_tem_um_limite_por_dia_inclusive_nos_seculos() {
        for (year, n) in [(1900, 365), (2000, 366), (2024, 366), (2025, 365), (2100, 365)] {
            let months = month_lengths(year);
            assert_eq!(months.iter().sum::<i32>(), n);
            let jan = to_min(&crate::SYSTEMTIME { wYear: year, wMonth: 1, wDay: 1, ..Default::default() });
            let days = boundaries(jan, n as usize);
            let mut i = 0;
            for (m, length) in months.into_iter().enumerate() {
                let first = from_min(days[i]);
                assert_eq!((first.wYear, first.wMonth, first.wDay), (year, m as u16 + 1, 1));
                i += length as usize;
            }
            assert_eq!(from_min(days[i]).wYear, year + 1);
        }
    }

    #[test]
    fn meias_noites_horario_de_verao_eventos_pontuais_e_calendario_oculto() {
        let days = [0, 1380, 2880, 4320];
        let mut app = App::default();
        app.cals.push(Cal { id: 5, name: String::new(), color: 0, on: false });
        for (start, end, all_day, cal) in [
            (-100, 0, false, 0),
            (-1, 1380, false, 0),
            (1379, 1381, false, 0),
            (1380, 1380, false, 0),
            (1400, 2880, true, 0),
            (30, 4000, false, 5),
            (4320, 5000, false, 0),
        ] {
            app.ev.push(Ev { start, end, all_day, cal, ..Default::default() });
        }
        let mut groups = group(&days, &app, &[RemItem { due: 1380, title: String::new(), done: false }]);
        assert_eq!(groups[0].events, [1, 2]);
        assert_eq!(groups[1].events, [2, 3, 4]);
        assert_eq!(groups[1].reminders, [0]);
        sort_month(&mut groups, &app.ev);
        assert_eq!(groups[1].events, [4, 2, 3]);
        assert_eq!(occupied(&days, &app), [true, true, false]);
    }

    #[test]
    fn indice_equivale_a_intersecao_dia_a_dia() {
        let days = [-8, -4, 0, 3, 8];
        for start in -11..12 {
            for end in -11..12 {
                let range = span(&days, start, end);
                for (i, pair) in days.windows(2).enumerate() {
                    let has = start < pair[1] && (end > pair[0] || (end <= start && start >= pair[0]));
                    assert_eq!(range.contains(&i), has, "{start}..{end}, dia {i}");
                }
            }
        }
    }
}
