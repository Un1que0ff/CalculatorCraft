//! Currency and crypto rates. Offline: rates are only downloaded when you press
//! Update, then kept in rates.json until the next Update. Any rate can be set by hand.
//! Sources (no key, nothing about you is sent): open.er-api.com (fiat, with
//! frankfurter.dev / ECB as fallback) and CoinGecko (crypto).

use crate::storage;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::Duration;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rates {
    /// Units per 1 US dollar.
    pub fiat: BTreeMap<String, f64>,
    /// Price of one coin in US dollars.
    pub crypto: BTreeMap<String, f64>,
    /// When the rates were downloaded (unix seconds).
    pub updated: i64,
    /// When the source last changed them (unix seconds).
    pub source_time: i64,
    pub source: String,
    /// Your own rates: units per 1 US dollar (they win over downloaded ones).
    pub manual: BTreeMap<String, f64>,
}

impl Rates {
    pub fn load() -> Self {
        storage::load(storage::RATES_FILE).unwrap_or_default()
    }
    pub fn save(&self) -> Result<(), String> {
        storage::save(storage::RATES_FILE, self)
    }
    pub fn is_empty(&self) -> bool {
        self.fiat.is_empty() && self.crypto.is_empty() && self.manual.is_empty()
    }
    pub fn is_crypto(&self, code: &str) -> bool {
        !self.manual.contains_key(code) && !self.fiat.contains_key(code) && (self.crypto.contains_key(code) || CRYPTO.iter().any(|c| c.0 == code))
    }

    /// Units of `code` per 1 US dollar. Only a positive rate counts: a 0 (a typo, or a
    /// bad download) would divide by zero.
    pub fn per_usd(&self, code: &str) -> Option<f64> {
        let ok = |v: &f64| v.is_finite() && *v > 0.0;
        if let Some(v) = self.manual.get(code).filter(|v| ok(v)) {
            return Some(*v);
        }
        if code == "USD" {
            return Some(1.0);
        }
        if let Some(v) = self.fiat.get(code).filter(|v| ok(v)) {
            return Some(*v);
        }
        self.crypto.get(code).filter(|p| ok(p)).map(|p| 1.0 / p).filter(ok)
    }

    pub fn convert(&self, amount: f64, from: &str, to: &str) -> Option<f64> {
        Some(crate::engine::tidy(amount / self.per_usd(from)? * self.per_usd(to)?)).filter(|v| v.is_finite())
    }

    /// Every currency that has a rate: fiat first, then crypto, then your own.
    pub fn codes(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut fiat: Vec<&String> = self.fiat.keys().collect();
        if !self.fiat.contains_key("USD") && (!self.fiat.is_empty() || !self.crypto.is_empty()) {
            out.push("USD".into());
        }
        fiat.sort();
        out.extend(fiat.into_iter().cloned());
        for (code, _, _) in CRYPTO {
            if self.crypto.contains_key(*code) && !out.iter().any(|c| c == code) {
                out.push(code.to_string());
            }
        }
        for code in self.manual.keys() {
            if !out.contains(code) {
                out.push(code.clone());
            }
        }
        out
    }
}

pub fn name(code: &str) -> &'static str {
    CRYPTO
        .iter()
        .find(|c| c.0 == code)
        .map(|c| c.2)
        .or_else(|| FIAT_NAMES.iter().find(|c| c.0 == code).map(|c| c.1))
        .unwrap_or("")
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).user_agent("CalculatorCraft rates").build().into()
}

pub fn get_text(url: &str) -> Result<String, String> {
    let mut resp = agent().get(url).call().map_err(|e| e.to_string())?;
    resp.body_mut().read_to_string().map_err(|e| e.to_string())
}

fn fetch_fiat() -> Result<(BTreeMap<String, f64>, i64, String), String> {
    let parse = |text: &str| -> Result<serde_json::Value, String> { serde_json::from_str(text).map_err(|e| e.to_string()) };
    let first = get_text("https://open.er-api.com/v6/latest/USD").and_then(|t| parse(&t)).and_then(|v| {
        if v["result"] != "success" {
            return Err("open.er-api.com did not send rates".into());
        }
        let rates = v["rates"].as_object().ok_or("no rates")?.iter().filter_map(|(k, x)| x.as_f64().map(|f| (k.clone(), f))).collect::<BTreeMap<_, _>>();
        Ok((rates, v["time_last_update_unix"].as_i64().unwrap_or(0), "open.er-api.com".to_string()))
    });
    match first {
        Ok(r) if !r.0.is_empty() => Ok(r),
        other => {
            let err = other.err().unwrap_or_default();
            let v = get_text("https://api.frankfurter.dev/v1/latest?base=USD").and_then(|t| parse(&t)).map_err(|e| format!("{err}; {e}"))?;
            let mut rates = v["rates"].as_object().ok_or("no rates")?.iter().filter_map(|(k, x)| x.as_f64().map(|f| (k.clone(), f))).collect::<BTreeMap<_, _>>();
            rates.insert("USD".into(), 1.0);
            let time = v["date"]
                .as_str()
                .and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
                .and_then(|d| d.and_hms_opt(16, 0, 0))
                .map(|d| d.and_utc().timestamp())
                .unwrap_or(0);
            Ok((rates, time, "frankfurter.dev (ECB)".to_string()))
        }
    }
}

fn fetch_crypto() -> Result<BTreeMap<String, f64>, String> {
    let ids: Vec<&str> = CRYPTO.iter().map(|c| c.1).collect();
    let url = format!("https://api.coingecko.com/api/v3/simple/price?ids={}&vs_currencies=usd", ids.join(","));
    let v: serde_json::Value = serde_json::from_str(&get_text(&url)?).map_err(|e| e.to_string())?;
    let mut out = BTreeMap::new();
    for (code, id, _) in CRYPTO {
        if let Some(p) = v[*id]["usd"].as_f64() {
            out.insert(code.to_string(), p);
        }
    }
    if out.is_empty() {
        return Err("CoinGecko sent no prices".into());
    }
    Ok(out)
}

/// Download fresh rates (runs on a background thread). Keeps your own rates.
/// Returns the new rates and a note about anything that failed.
pub fn fetch(old: &Rates) -> Result<(Rates, Option<String>), String> {
    let fiat = fetch_fiat();
    let crypto = fetch_crypto();
    let mut r = old.clone();
    let mut notes = Vec::new();
    let mut sources = Vec::new();
    match fiat {
        Ok((rates, time, src)) => {
            r.fiat = rates;
            r.source_time = time;
            sources.push(src);
        }
        Err(e) => notes.push(format!("Currencies: {e}")),
    }
    match crypto {
        Ok(c) => {
            r.crypto = c;
            sources.push("CoinGecko".into());
        }
        Err(e) => notes.push(format!("Crypto: {e}")),
    }
    if sources.is_empty() {
        return Err(notes.join("\n"));
    }
    r.updated = storage::unix_now();
    r.source = sources.join(", ");
    Ok((r, if notes.is_empty() { None } else { Some(notes.join("\n")) }))
}

/// (code, CoinGecko id, name)
pub const CRYPTO: &[(&str, &str, &str)] = &[
    ("BTC", "bitcoin", "Bitcoin"),
    ("ETH", "ethereum", "Ethereum"),
    ("USDT", "tether", "Tether"),
    ("BNB", "binancecoin", "BNB"),
    ("SOL", "solana", "Solana"),
    ("XRP", "ripple", "XRP"),
    ("USDC", "usd-coin", "USD Coin"),
    ("ADA", "cardano", "Cardano"),
    ("DOGE", "dogecoin", "Dogecoin"),
    ("TRX", "tron", "TRON"),
    ("TON", "the-open-network", "Toncoin"),
    ("AVAX", "avalanche-2", "Avalanche"),
    ("DOT", "polkadot", "Polkadot"),
    ("LINK", "chainlink", "Chainlink"),
    ("LTC", "litecoin", "Litecoin"),
    ("BCH", "bitcoin-cash", "Bitcoin Cash"),
    ("XLM", "stellar", "Stellar"),
    ("XMR", "monero", "Monero"),
    ("SHIB", "shiba-inu", "Shiba Inu"),
    ("UNI", "uniswap", "Uniswap"),
    ("NEAR", "near", "NEAR"),
    ("ICP", "internet-computer", "Internet Computer"),
    ("ETC", "ethereum-classic", "Ethereum Classic"),
    ("ATOM", "cosmos", "Cosmos"),
    ("SUI", "sui", "Sui"),
    ("APT", "aptos", "Aptos"),
    ("ARB", "arbitrum", "Arbitrum"),
    ("PEPE", "pepe", "Pepe"),
    ("DAI", "dai", "Dai"),
    ("POL", "polygon-ecosystem-token", "Polygon"),
];

pub const FIAT_NAMES: &[(&str, &str)] = &[
    ("AED", "UAE dirham"),
    ("AFN", "Afghan afghani"),
    ("ALL", "Albanian lek"),
    ("AMD", "Armenian dram"),
    ("ANG", "Netherlands Antillean guilder"),
    ("AOA", "Angolan kwanza"),
    ("ARS", "Argentine peso"),
    ("AUD", "Australian dollar"),
    ("AWG", "Aruban florin"),
    ("AZN", "Azerbaijani manat"),
    ("BAM", "Bosnia-Herzegovina mark"),
    ("BBD", "Barbadian dollar"),
    ("BDT", "Bangladeshi taka"),
    ("BGN", "Bulgarian lev"),
    ("BHD", "Bahraini dinar"),
    ("BIF", "Burundian franc"),
    ("BMD", "Bermudian dollar"),
    ("BND", "Brunei dollar"),
    ("BOB", "Bolivian boliviano"),
    ("BRL", "Brazilian real"),
    ("BSD", "Bahamian dollar"),
    ("BTN", "Bhutanese ngultrum"),
    ("BWP", "Botswana pula"),
    ("BYN", "Belarusian ruble"),
    ("BZD", "Belize dollar"),
    ("CAD", "Canadian dollar"),
    ("CDF", "Congolese franc"),
    ("CHF", "Swiss franc"),
    ("CLP", "Chilean peso"),
    ("CNY", "Chinese yuan"),
    ("COP", "Colombian peso"),
    ("CRC", "Costa Rican colón"),
    ("CUP", "Cuban peso"),
    ("CVE", "Cape Verdean escudo"),
    ("CZK", "Czech koruna"),
    ("DJF", "Djiboutian franc"),
    ("DKK", "Danish krone"),
    ("DOP", "Dominican peso"),
    ("DZD", "Algerian dinar"),
    ("EGP", "Egyptian pound"),
    ("ERN", "Eritrean nakfa"),
    ("ETB", "Ethiopian birr"),
    ("EUR", "Euro"),
    ("FJD", "Fijian dollar"),
    ("FKP", "Falkland Islands pound"),
    ("FOK", "Faroese króna"),
    ("GBP", "British pound"),
    ("GEL", "Georgian lari"),
    ("GGP", "Guernsey pound"),
    ("GHS", "Ghanaian cedi"),
    ("GIP", "Gibraltar pound"),
    ("GMD", "Gambian dalasi"),
    ("GNF", "Guinean franc"),
    ("GTQ", "Guatemalan quetzal"),
    ("GYD", "Guyanese dollar"),
    ("HKD", "Hong Kong dollar"),
    ("HNL", "Honduran lempira"),
    ("HRK", "Croatian kuna"),
    ("HTG", "Haitian gourde"),
    ("HUF", "Hungarian forint"),
    ("IDR", "Indonesian rupiah"),
    ("ILS", "Israeli new shekel"),
    ("IMP", "Manx pound"),
    ("INR", "Indian rupee"),
    ("IQD", "Iraqi dinar"),
    ("IRR", "Iranian rial"),
    ("ISK", "Icelandic króna"),
    ("JEP", "Jersey pound"),
    ("JMD", "Jamaican dollar"),
    ("JOD", "Jordanian dinar"),
    ("JPY", "Japanese yen"),
    ("KES", "Kenyan shilling"),
    ("KGS", "Kyrgyzstani som"),
    ("KHR", "Cambodian riel"),
    ("KID", "Kiribati dollar"),
    ("KMF", "Comorian franc"),
    ("KRW", "South Korean won"),
    ("KWD", "Kuwaiti dinar"),
    ("KYD", "Cayman Islands dollar"),
    ("KZT", "Kazakhstani tenge"),
    ("LAK", "Lao kip"),
    ("LBP", "Lebanese pound"),
    ("LKR", "Sri Lankan rupee"),
    ("LRD", "Liberian dollar"),
    ("LSL", "Lesotho loti"),
    ("LYD", "Libyan dinar"),
    ("MAD", "Moroccan dirham"),
    ("MDL", "Moldovan leu"),
    ("MGA", "Malagasy ariary"),
    ("MKD", "Macedonian denar"),
    ("MMK", "Myanmar kyat"),
    ("MNT", "Mongolian tögrög"),
    ("MOP", "Macanese pataca"),
    ("MRU", "Mauritanian ouguiya"),
    ("MUR", "Mauritian rupee"),
    ("MVR", "Maldivian rufiyaa"),
    ("MWK", "Malawian kwacha"),
    ("MXN", "Mexican peso"),
    ("MYR", "Malaysian ringgit"),
    ("MZN", "Mozambican metical"),
    ("NAD", "Namibian dollar"),
    ("NGN", "Nigerian naira"),
    ("NIO", "Nicaraguan córdoba"),
    ("NOK", "Norwegian krone"),
    ("NPR", "Nepalese rupee"),
    ("NZD", "New Zealand dollar"),
    ("OMR", "Omani rial"),
    ("PAB", "Panamanian balboa"),
    ("PEN", "Peruvian sol"),
    ("PGK", "Papua New Guinean kina"),
    ("PHP", "Philippine peso"),
    ("PKR", "Pakistani rupee"),
    ("PLN", "Polish złoty"),
    ("PYG", "Paraguayan guaraní"),
    ("QAR", "Qatari riyal"),
    ("RON", "Romanian leu"),
    ("RSD", "Serbian dinar"),
    ("RUB", "Russian ruble"),
    ("RWF", "Rwandan franc"),
    ("SAR", "Saudi riyal"),
    ("SBD", "Solomon Islands dollar"),
    ("SCR", "Seychellois rupee"),
    ("SDG", "Sudanese pound"),
    ("SEK", "Swedish krona"),
    ("SGD", "Singapore dollar"),
    ("SHP", "Saint Helena pound"),
    ("SLE", "Sierra Leonean leone"),
    ("SLL", "Sierra Leonean leone (old)"),
    ("SOS", "Somali shilling"),
    ("SRD", "Surinamese dollar"),
    ("SSP", "South Sudanese pound"),
    ("STN", "São Tomé and Príncipe dobra"),
    ("SYP", "Syrian pound"),
    ("SZL", "Eswatini lilangeni"),
    ("THB", "Thai baht"),
    ("TJS", "Tajikistani somoni"),
    ("TMT", "Turkmenistan manat"),
    ("TND", "Tunisian dinar"),
    ("TOP", "Tongan paʻanga"),
    ("TRY", "Turkish lira"),
    ("TTD", "Trinidad and Tobago dollar"),
    ("TVD", "Tuvaluan dollar"),
    ("TWD", "New Taiwan dollar"),
    ("TZS", "Tanzanian shilling"),
    ("UAH", "Ukrainian hryvnia"),
    ("UGX", "Ugandan shilling"),
    ("USD", "US dollar"),
    ("UYU", "Uruguayan peso"),
    ("UZS", "Uzbekistani som"),
    ("VES", "Venezuelan bolívar"),
    ("VND", "Vietnamese đồng"),
    ("VUV", "Vanuatu vatu"),
    ("WST", "Samoan tālā"),
    ("XAF", "Central African CFA franc"),
    ("XCD", "East Caribbean dollar"),
    ("XDR", "IMF special drawing rights"),
    ("XOF", "West African CFA franc"),
    ("XPF", "CFP franc"),
    ("YER", "Yemeni rial"),
    ("ZAR", "South African rand"),
    ("ZMW", "Zambian kwacha"),
    ("ZWL", "Zimbabwean dollar"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversion() {
        let mut r = Rates::default();
        r.fiat.insert("EUR".into(), 0.5);
        r.crypto.insert("BTC".into(), 100_000.0);
        assert_eq!(r.convert(10.0, "USD", "EUR"), Some(5.0));
        assert_eq!(r.convert(1.0, "BTC", "EUR"), Some(50_000.0));
        r.manual.insert("EUR".into(), 0.25);
        assert_eq!(r.convert(10.0, "USD", "EUR"), Some(2.5));
        assert_eq!(r.convert(1.0, "XXX", "EUR"), None);
    }

    #[test]
    fn bad_rates_are_ignored() {
        let mut r = Rates::default();
        r.fiat.insert("EUR".into(), 0.5);
        // A 0 or negative own rate falls back to the downloaded one.
        r.manual.insert("EUR".into(), 0.0);
        assert_eq!(r.convert(10.0, "USD", "EUR"), Some(5.0));
        r.manual.insert("EUR".into(), -3.0);
        assert_eq!(r.convert(10.0, "USD", "EUR"), Some(5.0));
        // With nothing usable there is no answer rather than "infinity".
        r.fiat.insert("JPY".into(), 0.0);
        assert_eq!(r.convert(10.0, "JPY", "EUR"), None);
        assert_eq!(r.convert(10.0, "EUR", "JPY"), None);
        r.crypto.insert("BTC".into(), 0.0);
        assert_eq!(r.convert(1.0, "BTC", "USD"), None);
        r.fiat.insert("NAN".into(), f64::NAN);
        assert_eq!(r.convert(1.0, "NAN", "USD"), None);
        r.fiat.insert("TINY".into(), 1e-300);
        assert_eq!(r.convert(1e300, "USD", "TINY"), Some(1.0));
        assert_eq!(r.convert(1e300, "TINY", "USD"), None, "too big to hold");
        // Any amount in one currency comes back the same after a round trip.
        assert_eq!(r.convert(r.convert(123.45, "USD", "EUR").unwrap(), "EUR", "USD"), Some(123.45));
        // codes() lists each code once.
        let codes = r.codes();
        let mut uniq = codes.clone();
        uniq.sort();
        uniq.dedup();
        assert_eq!(uniq.len(), codes.len());
    }
}
