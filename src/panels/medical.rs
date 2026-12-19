//! Medical calculators. For information only: not a medical device.

use super::{Out, PanelCx, handle_result};
use crate::widgets::{self, num_input, result_line};
use eframe::egui::{self, RichText, Ui};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MedCalc {
    Bmi,
    Bsa,
    Bmr,
    IdealWeight,
    BodyFat,
    Dose,
    Infusion,
    DrugRate,
    CrCl,
    Egfr,
    Map,
    Qtc,
    DueDate,
    Fluids,
    HeartZones,
    LabUnits,
}

impl MedCalc {
    const ALL: [MedCalc; 16] = [
        MedCalc::Bmi,
        MedCalc::Bsa,
        MedCalc::Bmr,
        MedCalc::IdealWeight,
        MedCalc::BodyFat,
        MedCalc::Dose,
        MedCalc::Infusion,
        MedCalc::DrugRate,
        MedCalc::CrCl,
        MedCalc::Egfr,
        MedCalc::Map,
        MedCalc::Qtc,
        MedCalc::DueDate,
        MedCalc::Fluids,
        MedCalc::HeartZones,
        MedCalc::LabUnits,
    ];
    fn label(self) -> &'static str {
        match self {
            MedCalc::Bmi => "Body mass index (BMI)",
            MedCalc::Bsa => "Body surface area (BSA)",
            MedCalc::Bmr => "Calories: BMR and daily need",
            MedCalc::IdealWeight => "Ideal body weight",
            MedCalc::BodyFat => "Body fat (US Navy)",
            MedCalc::Dose => "Dose by weight",
            MedCalc::Infusion => "Infusion and drip rate",
            MedCalc::DrugRate => "Drug rate (mcg/kg/min → mL/h)",
            MedCalc::CrCl => "Creatinine clearance (Cockcroft–Gault)",
            MedCalc::Egfr => "eGFR (CKD-EPI 2021)",
            MedCalc::Map => "Mean arterial pressure",
            MedCalc::Qtc => "Corrected QT (QTc)",
            MedCalc::DueDate => "Pregnancy due date",
            MedCalc::Fluids => "Maintenance fluids (4-2-1)",
            MedCalc::HeartZones => "Heart rate zones",
            MedCalc::LabUnits => "Lab units (mg/dL ↔ mmol/L)",
        }
    }
    fn icon(self) -> &'static str {
        match self {
            MedCalc::Bmi | MedCalc::IdealWeight | MedCalc::BodyFat => "person",
            MedCalc::Bsa => "ruler",
            MedCalc::Bmr => "fire",
            MedCalc::Dose | MedCalc::DrugRate => "pill",
            MedCalc::Infusion | MedCalc::Fluids => "drop",
            MedCalc::CrCl | MedCalc::Egfr | MedCalc::LabUnits => "flask",
            MedCalc::Map => "heart",
            MedCalc::Qtc | MedCalc::HeartZones => "heartbeat",
            MedCalc::DueDate => "baby",
        }
    }
}

pub struct MedicalState {
    pub calc: MedCalc,
    pub metric: bool,
    pub male: bool,
    pub age: f64,
    pub kg: f64,
    pub cm: f64,
    pub waist: f64,
    pub neck: f64,
    pub hip: f64,
    pub activity: usize,
    pub dose_mg_kg: f64,
    pub per_day: f64,
    pub conc_mg_ml: f64,
    pub max_mg: f64,
    pub volume_ml: f64,
    pub hours: f64,
    pub minutes: f64,
    pub drop_factor: f64,
    pub mcg_kg_min: f64,
    pub drug_mg: f64,
    pub drug_ml: f64,
    pub scr: f64,
    pub scr_umol: bool,
    pub sbp: f64,
    pub dbp: f64,
    pub qt: f64,
    pub hr: f64,
    pub lmp: [f64; 3],
    pub cycle: f64,
    pub lab: usize,
    pub lab_value: f64,
    pub lab_to_si: bool,
}

impl Default for MedicalState {
    fn default() -> Self {
        let today = chrono::Local::now().date_naive();
        use chrono::Datelike;
        Self {
            calc: MedCalc::Bmi,
            metric: true,
            male: true,
            age: 35.0,
            kg: 70.0,
            cm: 175.0,
            waist: 85.0,
            neck: 38.0,
            hip: 95.0,
            activity: 1,
            dose_mg_kg: 10.0,
            per_day: 3.0,
            conc_mg_ml: 20.0,
            max_mg: 0.0,
            volume_ml: 1000.0,
            hours: 8.0,
            minutes: 0.0,
            drop_factor: 20.0,
            mcg_kg_min: 5.0,
            drug_mg: 400.0,
            drug_ml: 250.0,
            scr: 1.0,
            scr_umol: false,
            sbp: 120.0,
            dbp: 80.0,
            qt: 400.0,
            hr: 72.0,
            lmp: [today.day() as f64, today.month() as f64, today.year() as f64],
            cycle: 28.0,
            lab: 0,
            lab_value: 100.0,
            lab_to_si: true,
        }
    }
}

const ACTIVITY: [(&str, f64); 5] = [
    ("Sedentary (little exercise)", 1.2),
    ("Light (1–3 days a week)", 1.375),
    ("Moderate (3–5 days a week)", 1.55),
    ("Very active (6–7 days)", 1.725),
    ("Extra active (hard work)", 1.9),
];

/// (analyte, conventional unit, SI unit, factor conventional→SI)
const LABS: [(&str, &str, &str, f64); 10] = [
    ("Glucose", "mg/dL", "mmol/L", 1.0 / 18.016),
    ("Cholesterol", "mg/dL", "mmol/L", 1.0 / 38.67),
    ("Triglycerides", "mg/dL", "mmol/L", 1.0 / 88.57),
    ("Creatinine", "mg/dL", "µmol/L", 88.4),
    ("Urea nitrogen (BUN)", "mg/dL", "mmol/L urea", 0.357),
    ("Uric acid", "mg/dL", "µmol/L", 59.48),
    ("Bilirubin", "mg/dL", "µmol/L", 17.1),
    ("Calcium", "mg/dL", "mmol/L", 0.2495),
    ("Hemoglobin", "g/dL", "g/L", 10.0),
    ("Hemoglobin (molar)", "g/dL", "mmol/L", 0.6206),
];

pub fn bmi(kg: f64, cm: f64) -> f64 {
    let m = cm / 100.0;
    kg / (m * m)
}

pub fn bmi_class(b: f64) -> &'static str {
    match b {
        b if b < 16.0 => "Severely underweight",
        b if b < 18.5 => "Underweight",
        b if b < 25.0 => "Normal weight",
        b if b < 30.0 => "Overweight",
        b if b < 35.0 => "Obesity class I",
        b if b < 40.0 => "Obesity class II",
        _ => "Obesity class III",
    }
}

pub fn mifflin(male: bool, kg: f64, cm: f64, age: f64) -> f64 {
    10.0 * kg + 6.25 * cm - 5.0 * age + if male { 5.0 } else { -161.0 }
}

pub fn cockcroft_gault(male: bool, age: f64, kg: f64, scr_mg_dl: f64) -> f64 {
    (140.0 - age) * kg / (72.0 * scr_mg_dl) * if male { 1.0 } else { 0.85 }
}

pub fn ckd_epi_2021(male: bool, age: f64, scr_mg_dl: f64) -> f64 {
    let (k, a) = if male { (0.9, -0.302) } else { (0.7, -0.241) };
    let r = scr_mg_dl / k;
    142.0 * r.min(1.0).powf(a) * r.max(1.0).powf(-1.200) * 0.9938f64.powf(age) * if male { 1.0 } else { 1.012 }
}

pub fn holliday_segar_ml_h(kg: f64) -> f64 {
    let a = kg.min(10.0) * 4.0;
    let b = (kg - 10.0).clamp(0.0, 10.0) * 2.0;
    let c = (kg - 20.0).max(0.0);
    a + b + c
}

fn field(ui: &mut Ui, cx: &PanelCx, label: &str, id: &str, v: &mut f64, unit: &str) {
    ui.label(label);
    ui.horizontal(|ui| {
        num_input(ui, ("med", id), v, cx.decimal, 110.0);
        ui.label(RichText::new(unit).color(cx.p.dim));
    });
    ui.end_row();
}

fn weight_height(ui: &mut Ui, cx: &PanelCx, st: &mut MedicalState, height: bool) {
    if st.metric {
        field(ui, cx, "Weight", "kg", &mut st.kg, "kg");
        if height {
            field(ui, cx, "Height", "cm", &mut st.cm, "cm");
        }
    } else {
        let mut lb = st.kg / 0.453_592_37;
        field(ui, cx, "Weight", "lb", &mut lb, "lb");
        st.kg = lb * 0.453_592_37;
        if height {
            let total_in = st.cm / 2.54;
            let mut ft = (total_in / 12.0).floor();
            let mut inch = total_in - ft * 12.0;
            ui.label("Height");
            ui.horizontal(|ui| {
                num_input(ui, ("med", "ft"), &mut ft, cx.decimal, 50.0);
                ui.label(RichText::new("ft").color(cx.p.dim));
                num_input(ui, ("med", "in"), &mut inch, cx.decimal, 60.0);
                ui.label(RichText::new("in").color(cx.p.dim));
            });
            ui.end_row();
            st.cm = (ft * 12.0 + inch) * 2.54;
        }
    }
}

fn sex_age(ui: &mut Ui, cx: &PanelCx, st: &mut MedicalState, age: bool) {
    ui.label("Sex");
    ui.horizontal(|ui| {
        widgets::segmented(ui, cx.p, &mut st.male, &[(true, "Male"), (false, "Female")]);
    });
    ui.end_row();
    if age {
        field(ui, cx, "Age", "age", &mut st.age, "years");
    }
}

pub fn ui(ui: &mut Ui, st: &mut MedicalState, cx: &PanelCx) -> Vec<Out> {
    let mut out = Vec::new();
    let p = cx.p;
    ui.horizontal(|ui| {
        ui.label(widgets::icon(st.calc.icon(), cx.icons, 18.0).color(p.accent));
        egui::ComboBox::from_id_salt("med-calc").selected_text(st.calc.label()).width((ui.available_width() - 130.0).max(150.0)).height(420.0).show_ui(ui, |ui| {
            for c in MedCalc::ALL {
                let text = RichText::new(format!("{}  {}", widgets::icon_char(c.icon()).map(String::from).unwrap_or_default(), c.label()));
                ui.selectable_value(&mut st.calc, c, text);
            }
        });
        widgets::segmented(ui, p, &mut st.metric, &[(true, "Metric"), (false, "US")]);
    });
    ui.add_space(6.0);
    crate::widgets::scroll_area(ui, cx.room, egui::ScrollArea::vertical(), |ui| {
        let grid = |ui: &mut Ui, add: &mut dyn FnMut(&mut Ui)| {
            egui::Grid::new(("med-grid", st_id(ui))).num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| add(ui));
        };
        match st.calc {
            MedCalc::Bmi => {
                grid(ui, &mut |ui| weight_height(ui, cx, st, true));
                let b = bmi(st.kg, st.cm);
                let m = st.cm / 100.0;
                handle_result(&mut out, result_line(ui, p, cx.icons, "BMI", b.is_finite().then_some(b), &cx.fixed(b, 1), "kg/m²", bmi_class(b)));
                let (lo, hi) = (18.5 * m * m, 24.9 * m * m);
                let (lo, hi, unit) = if st.metric { (lo, hi, "kg") } else { (lo / 0.453_592_37, hi / 0.453_592_37, "lb") };
                ui.label(RichText::new(format!("Healthy weight for this height: {} – {} {unit}", cx.fixed(lo, 1), cx.fixed(hi, 1))).color(p.dim));
                ui.label(RichText::new("WHO classes: under 18.5 underweight · 18.5–24.9 normal · 25–29.9 overweight · 30+ obesity").small().color(p.dim));
            }
            MedCalc::Bsa => {
                grid(ui, &mut |ui| weight_height(ui, cx, st, true));
                let most = (st.cm * st.kg / 3600.0).sqrt();
                let dub = 0.007184 * st.kg.powf(0.425) * st.cm.powf(0.725);
                handle_result(&mut out, result_line(ui, p, cx.icons, "BSA (Mosteller)", Some(most), &cx.fixed(most, 2), "m²", ""));
                handle_result(&mut out, result_line(ui, p, cx.icons, "BSA (Du Bois)", Some(dub), &cx.fixed(dub, 2), "m²", ""));
            }
            MedCalc::Bmr => {
                grid(ui, &mut |ui| {
                    sex_age(ui, cx, st, true);
                    weight_height(ui, cx, st, true);
                    ui.label("Activity");
                    egui::ComboBox::from_id_salt("med-act").selected_text(ACTIVITY[st.activity].0).show_ui(ui, |ui| {
                        for (i, (name, _)) in ACTIVITY.iter().enumerate() {
                            ui.selectable_value(&mut st.activity, i, *name);
                        }
                    });
                    ui.end_row();
                });
                let bmr = mifflin(st.male, st.kg, st.cm, st.age);
                let tdee = bmr * ACTIVITY[st.activity].1;
                handle_result(&mut out, result_line(ui, p, cx.icons, "Basal metabolic rate", Some(bmr), &cx.fixed(bmr, 0), "kcal/day", "Mifflin–St Jeor"));
                handle_result(&mut out, result_line(ui, p, cx.icons, "Daily calories", Some(tdee), &cx.fixed(tdee, 0), "kcal/day", ""));
                ui.label(RichText::new(format!("Lose ~0.5 kg a week: {} kcal · Gain: {} kcal", cx.fixed(tdee - 500.0, 0), cx.fixed(tdee + 300.0, 0))).color(p.dim));
            }
            MedCalc::IdealWeight => {
                grid(ui, &mut |ui| {
                    sex_age(ui, cx, st, false);
                    weight_height(ui, cx, st, true);
                });
                let inches_over = (st.cm / 2.54 - 60.0).max(0.0);
                let ibw = if st.male { 50.0 } else { 45.5 } + 2.3 * inches_over;
                let adj = ibw + 0.4 * (st.kg - ibw);
                let (f, unit) = if st.metric { (1.0, "kg") } else { (1.0 / 0.453_592_37, "lb") };
                handle_result(&mut out, result_line(ui, p, cx.icons, "Ideal body weight (Devine)", Some(ibw * f), &cx.fixed(ibw * f, 1), unit, ""));
                handle_result(&mut out, result_line(ui, p, cx.icons, "Adjusted body weight", Some(adj * f), &cx.fixed(adj * f, 1), unit, "IBW + 0.4 × (actual − IBW)"));
            }
            MedCalc::BodyFat => {
                grid(ui, &mut |ui| {
                    sex_age(ui, cx, st, false);
                    field(ui, cx, "Height", "bf-h", &mut st.cm, "cm");
                    field(ui, cx, "Waist (at navel)", "waist", &mut st.waist, "cm");
                    field(ui, cx, "Neck", "neck", &mut st.neck, "cm");
                    if !st.male {
                        field(ui, cx, "Hips", "hip", &mut st.hip, "cm");
                    }
                });
                let bf = if st.male {
                    495.0 / (1.0324 - 0.19077 * (st.waist - st.neck).log10() + 0.15456 * st.cm.log10()) - 450.0
                } else {
                    495.0 / (1.29579 - 0.35004 * (st.waist + st.hip - st.neck).log10() + 0.22100 * st.cm.log10()) - 450.0
                };
                handle_result(&mut out, result_line(ui, p, cx.icons, "Body fat", bf.is_finite().then_some(bf), &cx.fixed(bf, 1), "%", ""));
            }
            MedCalc::Dose => {
                grid(ui, &mut |ui| {
                    weight_height(ui, cx, st, false);
                    field(ui, cx, "Dose", "dose", &mut st.dose_mg_kg, "mg/kg per dose");
                    field(ui, cx, "Times a day", "perday", &mut st.per_day, "×");
                    field(ui, cx, "Concentration", "conc", &mut st.conc_mg_ml, "mg/mL (0 = none)");
                    field(ui, cx, "Maximum single dose", "max", &mut st.max_mg, "mg (0 = none)");
                });
                let mg = st.dose_mg_kg * st.kg;
                let capped = st.max_mg > 0.0 && mg > st.max_mg;
                let mg_used = if capped { st.max_mg } else { mg };
                handle_result(&mut out, result_line(ui, p, cx.icons, "Single dose", Some(mg_used), &cx.fixed(mg_used, 1), "mg", if capped { "Limited to the maximum dose" } else { "" }));
                handle_result(&mut out, result_line(ui, p, cx.icons, "Per day", Some(mg_used * st.per_day), &cx.fixed(mg_used * st.per_day, 1), "mg/day", ""));
                if st.conc_mg_ml > 0.0 {
                    let ml = mg_used / st.conc_mg_ml;
                    handle_result(&mut out, result_line(ui, p, cx.icons, "Volume per dose", Some(ml), &cx.fixed(ml, 2), "mL", ""));
                }
            }
            MedCalc::Infusion => {
                grid(ui, &mut |ui| {
                    field(ui, cx, "Volume", "vol", &mut st.volume_ml, "mL");
                    field(ui, cx, "Time", "hours", &mut st.hours, "hours");
                    field(ui, cx, "", "mins", &mut st.minutes, "minutes");
                    ui.label("Drop factor");
                    ui.horizontal(|ui| {
                        widgets::segmented(ui, p, &mut st.drop_factor, &[(10.0, "10"), (15.0, "15"), (20.0, "20"), (60.0, "60 (micro)")]);
                    });
                    ui.end_row();
                });
                let mins = st.hours * 60.0 + st.minutes;
                if mins > 0.0 {
                    let ml_h = st.volume_ml / mins * 60.0;
                    let gtt = st.volume_ml * st.drop_factor / mins;
                    handle_result(&mut out, result_line(ui, p, cx.icons, "Pump rate", Some(ml_h), &cx.fixed(ml_h, 1), "mL/h", ""));
                    handle_result(&mut out, result_line(ui, p, cx.icons, "Drip rate", Some(gtt), &cx.fixed(gtt, 0), "drops/min", &format!("{} drops every 15 s", cx.fixed(gtt / 4.0, 0))));
                }
            }
            MedCalc::DrugRate => {
                grid(ui, &mut |ui| {
                    weight_height(ui, cx, st, false);
                    field(ui, cx, "Dose", "mcgkgmin", &mut st.mcg_kg_min, "mcg/kg/min");
                    field(ui, cx, "Drug in bag", "drugmg", &mut st.drug_mg, "mg");
                    field(ui, cx, "Bag volume", "drugml", &mut st.drug_ml, "mL");
                });
                if st.drug_mg > 0.0 && st.drug_ml > 0.0 {
                    let conc = st.drug_mg * 1000.0 / st.drug_ml;
                    let rate = st.mcg_kg_min * st.kg * 60.0 / conc;
                    handle_result(&mut out, result_line(ui, p, cx.icons, "Infusion rate", Some(rate), &cx.fixed(rate, 2), "mL/h", &format!("Concentration {} mcg/mL", cx.fixed(conc, 1))));
                }
            }
            MedCalc::CrCl | MedCalc::Egfr => {
                grid(ui, &mut |ui| {
                    sex_age(ui, cx, st, true);
                    if st.calc == MedCalc::CrCl {
                        weight_height(ui, cx, st, false);
                    }
                    ui.label("Creatinine unit");
                    ui.horizontal(|ui| {
                        widgets::segmented(ui, p, &mut st.scr_umol, &[(false, "mg/dL"), (true, "µmol/L")]);
                    });
                    ui.end_row();
                    let mut shown = if st.scr_umol { st.scr * 88.4 } else { st.scr };
                    field(ui, cx, "Serum creatinine", "scr", &mut shown, if st.scr_umol { "µmol/L" } else { "mg/dL" });
                    st.scr = if st.scr_umol { shown / 88.4 } else { shown };
                });
                if st.scr > 0.0 {
                    if st.calc == MedCalc::CrCl {
                        let v = cockcroft_gault(st.male, st.age, st.kg, st.scr);
                        handle_result(&mut out, result_line(ui, p, cx.icons, "Creatinine clearance", v.is_finite().then_some(v), &cx.fixed(v, 0), "mL/min", ""));
                    } else {
                        let v = ckd_epi_2021(st.male, st.age, st.scr);
                        let stage = match v {
                            v if v >= 90.0 => "G1 normal or high",
                            v if v >= 60.0 => "G2 mildly decreased",
                            v if v >= 45.0 => "G3a mildly to moderately decreased",
                            v if v >= 30.0 => "G3b moderately to severely decreased",
                            v if v >= 15.0 => "G4 severely decreased",
                            _ => "G5 kidney failure",
                        };
                        handle_result(&mut out, result_line(ui, p, cx.icons, "eGFR", Some(v), &cx.fixed(v, 0), "mL/min/1.73 m²", stage));
                    }
                }
            }
            MedCalc::Map => {
                grid(ui, &mut |ui| {
                    field(ui, cx, "Systolic", "sbp", &mut st.sbp, "mmHg");
                    field(ui, cx, "Diastolic", "dbp", &mut st.dbp, "mmHg");
                });
                let map = (st.sbp + 2.0 * st.dbp) / 3.0;
                handle_result(&mut out, result_line(ui, p, cx.icons, "Mean arterial pressure", Some(map), &cx.fixed(map, 0), "mmHg", ""));
                handle_result(&mut out, result_line(ui, p, cx.icons, "Pulse pressure", Some(st.sbp - st.dbp), &cx.fixed(st.sbp - st.dbp, 0), "mmHg", ""));
            }
            MedCalc::Qtc => {
                grid(ui, &mut |ui| {
                    field(ui, cx, "QT interval", "qt", &mut st.qt, "ms");
                    field(ui, cx, "Heart rate", "hr", &mut st.hr, "bpm");
                });
                if st.hr > 0.0 {
                    let rr = 60.0 / st.hr;
                    let baz = st.qt / rr.sqrt();
                    let fri = st.qt / rr.cbrt();
                    let fra = st.qt + 154.0 * (1.0 - rr);
                    let hod = st.qt + 1.75 * (st.hr - 60.0);
                    handle_result(&mut out, result_line(ui, p, cx.icons, "QTc Bazett", Some(baz), &cx.fixed(baz, 0), "ms", ""));
                    handle_result(&mut out, result_line(ui, p, cx.icons, "QTc Fridericia", Some(fri), &cx.fixed(fri, 0), "ms", ""));
                    ui.label(RichText::new(format!("Framingham {} ms · Hodges {} ms · RR {} s", cx.fixed(fra, 0), cx.fixed(hod, 0), cx.fixed(rr, 3))).color(p.dim));
                }
            }
            MedCalc::DueDate => {
                grid(ui, &mut |ui| {
                    ui.label("First day of last period");
                    ui.horizontal(|ui| {
                        num_input(ui, ("med", "d"), &mut st.lmp[0], cx.decimal, 36.0);
                        ui.label(".");
                        num_input(ui, ("med", "m"), &mut st.lmp[1], cx.decimal, 36.0);
                        ui.label(".");
                        num_input(ui, ("med", "y"), &mut st.lmp[2], cx.decimal, 56.0);
                        ui.label(RichText::new("day . month . year").color(p.dim));
                    });
                    ui.end_row();
                    field(ui, cx, "Cycle length", "cycle", &mut st.cycle, "days");
                });
                match chrono::NaiveDate::from_ymd_opt(st.lmp[2] as i32, st.lmp[1] as u32, st.lmp[0] as u32) {
                    Some(lmp) => {
                        let shift = (st.cycle - 28.0).round() as i64;
                        let due = lmp + chrono::Duration::days(280 + shift);
                        let conception = lmp + chrono::Duration::days(14 + shift);
                        let today = chrono::Local::now().date_naive();
                        let days = (today - lmp).num_days();
                        result_line(ui, p, cx.icons, "Estimated due date", None, &due.format("%d %b %Y").to_string(), "", "Naegele's rule");
                        ui.label(RichText::new(format!("Conception about {}", conception.format("%d %b %Y"))).color(p.dim));
                        if (0..=300).contains(&days) {
                            ui.label(RichText::new(format!("Today: week {} + {} days ({} days to go)", days / 7, days % 7, (due - today).num_days())).color(p.text));
                        }
                    }
                    None => {
                        ui.label(RichText::new("Enter a valid date").color(p.danger));
                    }
                }
            }
            MedCalc::Fluids => {
                grid(ui, &mut |ui| weight_height(ui, cx, st, false));
                let ml_h = holliday_segar_ml_h(st.kg);
                handle_result(&mut out, result_line(ui, p, cx.icons, "Maintenance rate", Some(ml_h), &cx.fixed(ml_h, 0), "mL/h", "Holliday–Segar"));
                handle_result(&mut out, result_line(ui, p, cx.icons, "Per day", Some(ml_h * 24.0), &cx.fixed(ml_h * 24.0, 0), "mL/day", ""));
            }
            MedCalc::HeartZones => {
                grid(ui, &mut |ui| field(ui, cx, "Age", "hz-age", &mut st.age, "years"));
                let max = 220.0 - st.age;
                let tanaka = 208.0 - 0.7 * st.age;
                handle_result(&mut out, result_line(ui, p, cx.icons, "Maximum heart rate", Some(max), &cx.fixed(max, 0), "bpm", &format!("Tanaka formula: {} bpm", cx.fixed(tanaka, 0))));
                egui::Grid::new("zones").striped(true).num_columns(3).spacing([18.0, 6.0]).show(ui, |ui| {
                    for (name, lo, hi) in [("1 Very light", 0.5, 0.6), ("2 Light (fat burn)", 0.6, 0.7), ("3 Moderate (aerobic)", 0.7, 0.8), ("4 Hard (threshold)", 0.8, 0.9), ("5 Maximum", 0.9, 1.0)] {
                        ui.label(name);
                        ui.label(format!("{}–{}%", (lo * 100.0) as i32, (hi * 100.0) as i32));
                        ui.label(RichText::new(format!("{} – {} bpm", cx.fixed(max * lo, 0), cx.fixed(max * hi, 0))).strong());
                        ui.end_row();
                    }
                });
            }
            MedCalc::LabUnits => {
                let (name, conv, si, f) = LABS[st.lab];
                grid(ui, &mut |ui| {
                    ui.label("Test");
                    egui::ComboBox::from_id_salt("lab").selected_text(name).show_ui(ui, |ui| {
                        for (i, l) in LABS.iter().enumerate() {
                            ui.selectable_value(&mut st.lab, i, l.0);
                        }
                    });
                    ui.end_row();
                    ui.label("Direction");
                    ui.horizontal(|ui| {
                        widgets::segmented(ui, p, &mut st.lab_to_si, &[(true, &format!("{conv} → {si}")), (false, &format!("{si} → {conv}"))]);
                    });
                    ui.end_row();
                    field(ui, cx, "Value", "labv", &mut st.lab_value, if st.lab_to_si { conv } else { si });
                });
                let (v, unit) = if st.lab_to_si { (st.lab_value * f, si) } else { (st.lab_value / f, conv) };
                handle_result(&mut out, result_line(ui, p, cx.icons, name, Some(v), &cx.fixed(v, 2), unit, ""));
            }
        }
        ui.add_space(10.0);
        ui.label(RichText::new("For information only. Not a medical device: check every result with a professional and local guidelines.").small().color(p.dim));
    });
    out
}

fn st_id(ui: &Ui) -> egui::Id {
    ui.scope_id()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formulas() {
        assert!((bmi(70.0, 175.0) - 22.857).abs() < 0.01);
        assert_eq!(bmi_class(22.0), "Normal weight");
        assert!((mifflin(true, 70.0, 175.0, 35.0) - 1623.75).abs() < 0.01);
        assert!((cockcroft_gault(true, 60.0, 72.0, 1.0) - 80.0).abs() < 0.01);
        assert_eq!(holliday_segar_ml_h(25.0), 65.0);
        let e = ckd_epi_2021(true, 50.0, 1.0);
        assert!((e - 91.7).abs() < 1.0, "{e}");
    }
}
