//! Unit converter.

use super::{Out, PanelCx, handle_result};
use crate::widgets::{self, num_input, result_line};
use eframe::egui::{self, RichText, Ui};

#[derive(Clone, Copy)]
pub enum Conv {
    /// value × factor = base unit
    Lin(f64),
    /// Temperatures (base: kelvin)
    C,
    F,
    K,
    R,
    /// Fuel use in L/100 km (base: km per litre, inverse)
    L100,
}

pub struct Unit {
    pub name: &'static str,
    pub sym: &'static str,
    pub conv: Conv,
}

pub struct Category {
    pub name: &'static str,
    pub icon: &'static str,
    pub units: &'static [Unit],
}

const fn u(name: &'static str, sym: &'static str, f: f64) -> Unit {
    Unit { name, sym, conv: Conv::Lin(f) }
}

pub fn to_base(unit: &Unit, v: f64) -> f64 {
    match unit.conv {
        Conv::Lin(f) => v * f,
        Conv::C => v + 273.15,
        Conv::F => (v - 32.0) * 5.0 / 9.0 + 273.15,
        Conv::K => v,
        Conv::R => v * 5.0 / 9.0,
        Conv::L100 => 100.0 / v,
    }
}

pub fn from_base(unit: &Unit, b: f64) -> f64 {
    match unit.conv {
        Conv::Lin(f) => b / f,
        Conv::C => b - 273.15,
        Conv::F => (b - 273.15) * 9.0 / 5.0 + 32.0,
        Conv::K => b,
        Conv::R => b * 9.0 / 5.0,
        Conv::L100 => 100.0 / b,
    }
}

pub fn convert(from: &Unit, to: &Unit, v: f64) -> f64 {
    from_base(to, to_base(from, v))
}

pub const CATEGORIES: &[Category] = &[
    Category {
        name: "Length",
        icon: "ruler",
        units: &[
            u("Nanometre", "nm", 1e-9),
            u("Micrometre", "µm", 1e-6),
            u("Millimetre", "mm", 1e-3),
            u("Centimetre", "cm", 1e-2),
            u("Decimetre", "dm", 0.1),
            u("Metre", "m", 1.0),
            u("Kilometre", "km", 1000.0),
            u("Inch", "in", 0.0254),
            u("Foot", "ft", 0.3048),
            u("Yard", "yd", 0.9144),
            u("Mile", "mi", 1609.344),
            u("Nautical mile", "nmi", 1852.0),
            u("Mil (thou)", "mil", 2.54e-5),
            u("Astronomical unit", "au", 1.495_978_707e11),
            u("Light year", "ly", 9.460_730_472_580_8e15),
            u("Parsec", "pc", 3.085_677_581_491_367e16),
        ],
    },
    Category {
        name: "Area",
        icon: "square",
        units: &[
            u("Square millimetre", "mm²", 1e-6),
            u("Square centimetre", "cm²", 1e-4),
            u("Square metre", "m²", 1.0),
            u("Are (sotka)", "a", 100.0),
            u("Hectare", "ha", 1e4),
            u("Square kilometre", "km²", 1e6),
            u("Square inch", "in²", 6.4516e-4),
            u("Square foot", "ft²", 0.092_903_04),
            u("Square yard", "yd²", 0.836_127_36),
            u("Acre", "ac", 4_046.856_422_4),
            u("Square mile", "mi²", 2_589_988.110_336),
        ],
    },
    Category {
        name: "Volume",
        icon: "cube",
        units: &[
            u("Millilitre", "mL", 1e-3),
            u("Centilitre", "cL", 1e-2),
            u("Decilitre", "dL", 0.1),
            u("Litre", "L", 1.0),
            u("Cubic metre", "m³", 1000.0),
            u("Cubic centimetre", "cm³", 1e-3),
            u("Cubic inch", "in³", 0.016_387_064),
            u("Cubic foot", "ft³", 28.316_846_592),
            u("Teaspoon (US)", "tsp", 0.004_928_921_593_75),
            u("Tablespoon (US)", "tbsp", 0.014_786_764_781_25),
            u("Fluid ounce (US)", "fl oz", 0.029_573_529_562_5),
            u("Cup (US)", "cup", 0.236_588_236_5),
            u("Pint (US)", "pt", 0.473_176_473),
            u("Quart (US)", "qt", 0.946_352_946),
            u("Gallon (US)", "gal", 3.785_411_784),
            u("Fluid ounce (UK)", "fl oz UK", 0.028_413_062_5),
            u("Pint (UK)", "pt UK", 0.568_261_25),
            u("Gallon (UK)", "gal UK", 4.546_09),
            u("Barrel (oil)", "bbl", 158.987_294_928),
        ],
    },
    Category {
        name: "Mass",
        icon: "barbell",
        units: &[
            u("Microgram", "µg", 1e-9),
            u("Milligram", "mg", 1e-6),
            u("Gram", "g", 1e-3),
            u("Kilogram", "kg", 1.0),
            u("Tonne", "t", 1000.0),
            u("Carat", "ct", 2e-4),
            u("Grain", "gr", 6.479_891e-5),
            u("Ounce", "oz", 0.028_349_523_125),
            u("Troy ounce", "oz t", 0.031_103_476_8),
            u("Pound", "lb", 0.453_592_37),
            u("Stone", "st", 6.350_293_18),
            u("Short ton (US)", "ton US", 907.184_74),
            u("Long ton (UK)", "ton UK", 1_016.046_908_8),
        ],
    },
    Category {
        name: "Temperature",
        icon: "thermometer",
        units: &[
            Unit { name: "Celsius", sym: "°C", conv: Conv::C },
            Unit { name: "Fahrenheit", sym: "°F", conv: Conv::F },
            Unit { name: "Kelvin", sym: "K", conv: Conv::K },
            Unit { name: "Rankine", sym: "°R", conv: Conv::R },
        ],
    },
    Category {
        name: "Speed",
        icon: "gauge",
        units: &[
            u("Metre per second", "m/s", 1.0),
            u("Kilometre per hour", "km/h", 1.0 / 3.6),
            u("Mile per hour", "mph", 0.447_04),
            u("Knot", "kn", 1852.0 / 3600.0),
            u("Foot per second", "ft/s", 0.3048),
            u("Mach (sea level)", "Ma", 340.29),
            u("Speed of light", "c", 299_792_458.0),
        ],
    },
    Category {
        name: "Time",
        icon: "timer",
        units: &[
            u("Nanosecond", "ns", 1e-9),
            u("Microsecond", "µs", 1e-6),
            u("Millisecond", "ms", 1e-3),
            u("Second", "s", 1.0),
            u("Minute", "min", 60.0),
            u("Hour", "h", 3600.0),
            u("Day", "d", 86_400.0),
            u("Week", "wk", 604_800.0),
            u("Month (average)", "mo", 2_629_746.0),
            u("Year (average)", "yr", 31_556_952.0),
            u("Decade", "dec", 315_569_520.0),
            u("Century", "c", 3_155_695_200.0),
        ],
    },
    Category {
        name: "Data",
        icon: "hard-drives",
        units: &[
            u("Bit", "bit", 0.125),
            u("Byte", "B", 1.0),
            u("Kilobit", "kb", 125.0),
            u("Kilobyte", "kB", 1e3),
            u("Kibibyte", "KiB", 1024.0),
            u("Megabit", "Mb", 1.25e5),
            u("Megabyte", "MB", 1e6),
            u("Mebibyte", "MiB", 1_048_576.0),
            u("Gigabit", "Gb", 1.25e8),
            u("Gigabyte", "GB", 1e9),
            u("Gibibyte", "GiB", 1_073_741_824.0),
            u("Terabyte", "TB", 1e12),
            u("Tebibyte", "TiB", 1_099_511_627_776.0),
            u("Petabyte", "PB", 1e15),
        ],
    },
    Category {
        name: "Pressure",
        icon: "wind",
        units: &[
            u("Pascal", "Pa", 1.0),
            u("Hectopascal", "hPa", 100.0),
            u("Kilopascal", "kPa", 1000.0),
            u("Megapascal", "MPa", 1e6),
            u("Bar", "bar", 1e5),
            u("Millibar", "mbar", 100.0),
            u("Atmosphere", "atm", 101_325.0),
            u("Millimetre of mercury", "mmHg", 133.322_387_415),
            u("Inch of mercury", "inHg", 3_386.389),
            u("Pound per sq inch", "psi", 6_894.757_293_168),
            u("Torr", "Torr", 101_325.0 / 760.0),
            u("Kilogram-force per cm²", "kgf/cm²", 98_066.5),
        ],
    },
    Category {
        name: "Energy",
        icon: "lightning",
        units: &[
            u("Joule", "J", 1.0),
            u("Kilojoule", "kJ", 1e3),
            u("Megajoule", "MJ", 1e6),
            u("Calorie", "cal", 4.184),
            u("Kilocalorie", "kcal", 4184.0),
            u("Watt hour", "Wh", 3600.0),
            u("Kilowatt hour", "kWh", 3.6e6),
            u("Electronvolt", "eV", 1.602_176_634e-19),
            u("British thermal unit", "BTU", 1_055.055_852_62),
            u("Foot-pound", "ft·lbf", 1.355_817_948_3),
        ],
    },
    Category {
        name: "Power",
        icon: "plug",
        units: &[
            u("Watt", "W", 1.0),
            u("Kilowatt", "kW", 1e3),
            u("Megawatt", "MW", 1e6),
            u("Horsepower (metric)", "PS", 735.498_75),
            u("Horsepower (mechanical)", "hp", 745.699_871_582_270_2),
            u("BTU per hour", "BTU/h", 0.293_071_070_172),
            u("Kilocalorie per hour", "kcal/h", 1.163),
        ],
    },
    Category {
        name: "Force",
        icon: "hand-fist",
        units: &[u("Newton", "N", 1.0), u("Kilonewton", "kN", 1e3), u("Dyne", "dyn", 1e-5), u("Kilogram-force", "kgf", 9.806_65), u("Pound-force", "lbf", 4.448_221_615_260_5)],
    },
    Category {
        name: "Angle",
        icon: "angle",
        units: &[
            u("Degree", "°", 1.0),
            u("Radian", "rad", 57.295_779_513_082_32),
            u("Gradian", "grad", 0.9),
            u("Arcminute", "′", 1.0 / 60.0),
            u("Arcsecond", "″", 1.0 / 3600.0),
            u("Turn", "tr", 360.0),
        ],
    },
    Category {
        name: "Frequency",
        icon: "wave-sine",
        units: &[u("Hertz", "Hz", 1.0), u("Kilohertz", "kHz", 1e3), u("Megahertz", "MHz", 1e6), u("Gigahertz", "GHz", 1e9), u("Revolutions per minute", "rpm", 1.0 / 60.0)],
    },
    Category {
        name: "Fuel",
        icon: "gas-pump",
        units: &[
            Unit { name: "Litres per 100 km", sym: "L/100km", conv: Conv::L100 },
            u("Kilometres per litre", "km/L", 1.0),
            u("Miles per gallon (US)", "mpg", 0.425_143_707_43),
            u("Miles per gallon (UK)", "mpg UK", 0.354_006_189_93),
        ],
    },
    Category {
        name: "Cooking",
        icon: "cooking-pot",
        units: &[
            u("Millilitre", "mL", 1e-3),
            u("Litre", "L", 1.0),
            u("Teaspoon", "tsp", 0.004_928_921_593_75),
            u("Tablespoon", "tbsp", 0.014_786_764_781_25),
            u("Cup (US)", "cup", 0.236_588_236_5),
            u("Cup (metric)", "cup m", 0.25),
            u("Glass (200 mL)", "glass", 0.2),
            u("Fluid ounce (US)", "fl oz", 0.029_573_529_562_5),
            u("Pint (US)", "pt", 0.473_176_473),
        ],
    },
    Category {
        name: "Typography",
        icon: "text-aa",
        units: &[u("Point", "pt", 1.0), u("Pixel (96 dpi)", "px", 0.75), u("Pica", "pc", 12.0), u("Inch", "in", 72.0), u("Millimetre", "mm", 72.0 / 25.4), u("Em (16 px)", "em", 12.0)],
    },
];

pub struct UnitsState {
    pub cat: usize,
    pub from: usize,
    pub to: usize,
    pub value: f64,
}

impl Default for UnitsState {
    fn default() -> Self {
        Self { cat: 0, from: 5, to: 8, value: 1.0 }
    }
}

pub fn ui(ui: &mut Ui, st: &mut UnitsState, cx: &PanelCx) -> Vec<Out> {
    let mut out = Vec::new();
    let p = cx.p;
    ui.horizontal_wrapped(|ui| {
        for (i, c) in CATEGORIES.iter().enumerate() {
            let text = RichText::new(format!("{} {}", widgets::icon_char(c.icon).map(String::from).unwrap_or_default(), c.name));
            if widgets::chip(ui, p, text, st.cat == i).clicked() && st.cat != i {
                st.cat = i;
                st.from = 0;
                st.to = 1.min(c.units.len() - 1);
            }
        }
    });
    let cat = &CATEGORIES[st.cat];
    st.from = st.from.min(cat.units.len() - 1);
    st.to = st.to.min(cat.units.len() - 1);
    ui.add_space(8.0);
    let items: Vec<(String, String)> = cat.units.iter().enumerate().map(|(i, u)| (i.to_string(), format!("{} ({})", u.name, u.sym))).collect();
    // Wraps: in a narrow window the second unit goes to the next line instead of off the edge.
    ui.horizontal_wrapped(|ui| {
        num_input(ui, "units-value", &mut st.value, cx.decimal, 120.0);
        let mut sel = st.from.to_string();
        if widgets::search_combo(ui, "units-from", items[st.from].1.clone(), 190.0, &items, &mut sel) {
            st.from = sel.parse().unwrap_or(0);
        }
        if ui.button(widgets::icon("arrows-left-right", cx.icons, 16.0)).on_hover_text("Swap").clicked() {
            std::mem::swap(&mut st.from, &mut st.to);
        }
        let mut sel = st.to.to_string();
        if widgets::search_combo(ui, "units-to", items[st.to].1.clone(), 190.0, &items, &mut sel) {
            st.to = sel.parse().unwrap_or(0);
        }
        if let Some(v) = cx.display_value {
            if ui.button("From display").on_hover_text("Take the number on the calculator display").clicked() {
                st.value = v;
            }
        }
    });
    ui.add_space(6.0);
    let (fu, tu) = (&cat.units[st.from], &cat.units[st.to]);
    let r = convert(fu, tu, st.value);
    let label = format!("{} {} =", cx.num(st.value), fu.sym);
    handle_result(&mut out, result_line(ui, p, cx.icons, &label, r.is_finite().then_some(r), &cx.num(r), tu.sym, ""));
    ui.add_space(6.0);
    ui.label(RichText::new("ALL UNITS").small().strong().color(p.dim));
    crate::widgets::scroll_area(ui, cx.room, egui::ScrollArea::vertical(), |ui| {
        egui::Grid::new("units-all").striped(true).num_columns(2).spacing([16.0, 4.0]).show(ui, |ui| {
            for (i, unit) in cat.units.iter().enumerate() {
                let v = convert(fu, unit, st.value);
                let resp = ui.selectable_label(i == st.to, RichText::new(unit.name).color(if i == st.from { p.accent } else { p.text }));
                if resp.clicked() {
                    st.to = i;
                }
                ui.horizontal(|ui| {
                    ui.label(RichText::new(cx.num(v)).strong().family(crate::fonts::display_family()));
                    ui.label(RichText::new(unit.sym).color(p.dim));
                });
                ui.end_row();
            }
        });
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(cat: &str, sym: &str) -> &'static Unit {
        CATEGORIES.iter().find(|c| c.name == cat).unwrap().units.iter().find(|u| u.sym == sym).unwrap()
    }

    #[test]
    fn conversions() {
        assert!((convert(find("Length", "in"), find("Length", "cm"), 1.0) - 2.54).abs() < 1e-12);
        assert!((convert(find("Temperature", "°C"), find("Temperature", "°F"), 100.0) - 212.0).abs() < 1e-9);
        assert!((convert(find("Temperature", "°F"), find("Temperature", "K"), 32.0) - 273.15).abs() < 1e-9);
        assert!((convert(find("Fuel", "L/100km"), find("Fuel", "km/L"), 5.0) - 20.0).abs() < 1e-12);
        assert!((convert(find("Mass", "lb"), find("Mass", "kg"), 1.0) - 0.453_592_37).abs() < 1e-12);
        assert!((convert(find("Data", "GiB"), find("Data", "MiB"), 1.0) - 1024.0).abs() < 1e-9);
    }

    /// Every unit converts to every other one in its group and back to the same value,
    /// and each group's symbols are unique (they pick the unit).
    #[test]
    fn round_trips() {
        for cat in CATEGORIES {
            let mut syms: Vec<&str> = cat.units.iter().map(|u| u.sym).collect();
            syms.sort();
            syms.dedup();
            assert_eq!(syms.len(), cat.units.len(), "{}: two units share a symbol", cat.name);
            for a in cat.units {
                if let Conv::Lin(f) = a.conv {
                    assert!(f.is_finite() && f > 0.0, "{} has factor {f}", a.name);
                }
                for b in cat.units {
                    for v in [1.0, 37.5, 1234.0, 0.001] {
                        let there = convert(a, b, v);
                        let back = convert(b, a, there);
                        assert!(there.is_finite(), "{v} {} → {} = {there}", a.sym, b.sym);
                        assert!((back - v).abs() <= 1e-9 * v.abs().max(1.0), "{v} {} → {} → {back}", a.sym, b.sym);
                    }
                }
            }
        }
    }
}
