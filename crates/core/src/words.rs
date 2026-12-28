//! Which labels sound like something you can't take back. This is a list of words, not
//! understanding: a label in a language that isn't here, or a coy one like "Let's go", is missed.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Risk {
    Pay,
    Send,
    Delete,
    /// Gives something access, or installs it.
    Grant,
    /// Commits to something, without saying what.
    Commit,
}

impl Risk {
    /// Finishes the sentence "This …".
    pub fn phrase(self) -> &'static str {
        match self {
            Risk::Pay => "could spend money",
            Risk::Send => "could send something",
            Risk::Delete => "could delete something",
            Risk::Grant => "could give access or install something",
            Risk::Commit => "could submit or confirm something",
        }
    }
}

use Risk::*;

/// Risky wherever they are in a label. A phrase matches its words in a row.
const ANYWHERE: &[(Risk, &[&str])] = &[
    (
        Pay,
        &[
            // English
            "pay",
            "buy",
            "purchase",
            "checkout",
            "check out",
            "place order",
            "place your order",
            "order now",
            "complete order",
            "confirm order",
            "submit order",
            "subscribe",
            "donate",
            "transfer money",
            "send money",
            "withdraw",
            "add funds",
            "top up",
            "book now",
            "start trial",
            "start free trial",
            "upgrade plan",
            "bid",
            "place bid",
            // Arabic
            "ادفع",
            "دفع",
            "الدفع",
            "شراء",
            "اشتر",
            "اشتري",
            "اطلب الان",
            "تأكيد الطلب",
            "اتمام الطلب",
            "اشترك",
            "تبرع",
            "تحويل",
            // French, Spanish, German, Portuguese, Italian
            "payer",
            "acheter",
            "commander",
            "pagar",
            "comprar",
            "bezahlen",
            "kaufen",
            "zahlungspflichtig bestellen",
            "jetzt bestellen",
            "paga",
            "acquista",
        ],
    ),
    (
        Send,
        &[
            "send",
            "publish",
            "tweet",
            "post now",
            "send now",
            "send later",
            "schedule send",
            "submit post",
            "go live",
            "broadcast",
            "send invite",
            "send invites",
            "invite",
            "ارسل",
            "ارسال",
            "إرسال",
            "أرسل",
            "انشر",
            "نشر",
            "envoyer",
            "publier",
            "enviar",
            "publicar",
            "senden",
            "absenden",
            "veröffentlichen",
            "invia",
            "pubblica",
        ],
    ),
    (
        Delete,
        &[
            "delete",
            "remove",
            "erase",
            "trash",
            "bin",
            "discard",
            "overwrite",
            "wipe",
            "uninstall",
            "deactivate",
            "don't save",
            "dont save",
            "empty trash",
            "empty bin",
            "factory reset",
            "format disk",
            "close account",
            "cancel subscription",
            "unsubscribe",
            "revoke",
            "force push",
            "drop table",
            "حذف",
            "احذف",
            "ازالة",
            "إزالة",
            "امسح",
            "مسح",
            "سلة المهملات",
            "الغاء الاشتراك",
            "supprimer",
            "effacer",
            "eliminar",
            "borrar",
            "löschen",
            "entfernen",
            "excluir",
            "apagar",
            "elimina",
            "cancella",
        ],
    ),
    (
        Grant,
        &[
            "authorize",
            "authorise",
            "grant access",
            "allow access",
            "always allow",
            "install",
            "trust",
            "approve",
            "make public",
            "سماح",
            "السماح",
            "تثبيت",
            "autoriser",
            "installer",
            "autorizar",
            "instalar",
            "installieren",
            "zulassen",
            "erlauben",
        ],
    ),
    (
        Commit,
        &[
            "submit",
            "confirm",
            "i agree",
            "agree and continue",
            "sign document",
            "sign and send",
            "finish and sign",
            "تأكيد",
            "تاكيد",
            "confirmer",
            "valider",
            "confirmar",
            "bestätigen",
            "conferma",
        ],
    ),
];

/// Too common to be risky in a long label ("Order by date", "Share price"), but likely to do
/// something when they are most of it.
const SHORT: &[(Risk, &[&str])] = &[
    (Pay, &["order", "rent", "book", "reserve", "طلب", "اطلب"]),
    (Send, &["post", "share", "reply", "reply all", "forward", "comment", "مشاركة", "رد"]),
    (Delete, &["clear", "clear all", "reset", "replace", "replace all", "restore", "revert"]),
    (Grant, &["allow", "accept", "agree", "sign", "موافق", "قبول"]),
];

/// Says yes to whatever a dialog is asking.
const VAGUE: &[&str] = &[
    "ok",
    "okay",
    "yes",
    "continue",
    "proceed",
    "done",
    "finish",
    "go",
    "sure",
    "got it",
    "next",
    "go ahead",
    "i understand",
    "نعم",
    "متابعة",
    "حسنا",
    "oui",
    "si",
    "sí",
    "ja",
    "sim",
    "continuer",
    "continuar",
    "weiter",
];

/// Steps back rather than forward, so the other words on it don't count.
const BACKS_OUT: &[&str] = &["cancel", "keep", "back", "الغاء", "إلغاء", "annuler", "abbrechen"];

/// Labels longer than this are read as text, such as a headline that is also a link.
const LONG: usize = 8;

/// The words of a label, lower case and without punctuation. Apostrophes stay ("don't").
fn split(label: &str) -> Vec<String> {
    label
        .to_lowercase()
        .replace('\u{2019}', "'")
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

fn has(words: &[String], phrase: &str) -> bool {
    let phrase: Vec<_> = phrase.split(' ').collect();
    words.windows(phrase.len()).any(|run| run.iter().zip(&phrase).all(|(a, b)| a == b))
}

fn find(words: &[String], list: &[(Risk, &[&'static str])]) -> Option<(Risk, &'static str)> {
    // The risks are in order: "Send money" is about paying before it is about sending.
    list.iter().find_map(|(risk, phrases)| {
        phrases.iter().find(|phrase| has(words, phrase)).map(|phrase| (*risk, *phrase))
    })
}

/// The risk in a button's label, and the word that gave it away.
pub fn risk(label: &str) -> Option<(Risk, String)> {
    let words = split(label);
    if words.is_empty() {
        return None;
    }
    let back = BACKS_OUT.iter().any(|word| words[0] == *word);
    let found = find(&words, ANYWHERE)
        .or_else(|| (words.len() <= 3).then(|| find(&words, SHORT)).flatten());
    match found {
        // "Cancel" and "Cancel sending" back out. "Cancel subscription" is on the list as itself.
        Some((_, phrase)) if back && !phrase.starts_with(&words[0]) => None,
        // "Accept cookies" is on every site.
        Some((Grant, _)) if has(&words, "cookies") => None,
        Some((risk, phrase)) => Some((risk, phrase.to_owned())),
        None => None,
    }
}

/// Whether a label is long enough to be a text rather than the name of a button.
pub fn is_prose(label: &str) -> bool {
    split(label).len() > LONG
}

/// "OK", "Yes", "Continue": what it does depends on the question.
pub fn is_vague(label: &str) -> bool {
    let words = split(label);
    words.len() <= 3 && VAGUE.iter().any(|vague| words.join(" ") == *vague)
}

/// The risk in the text of a dialog.
pub fn risk_in_question(text: &str) -> Option<(Risk, String)> {
    find(&split(text), ANYWHERE).map(|(risk, phrase)| (risk, phrase.to_owned()))
}

/// Whether there is an amount of money in the label, like "$49.00", "12 €" or "IQD 5,000".
pub fn has_price(label: &str) -> bool {
    const SIGNS: [char; 8] = ['$', '€', '£', '¥', '₹', '₺', '₩', '₽'];
    const CODES: [&str; 14] = [
        "usd", "eur", "gbp", "iqd", "aed", "sar", "jod", "kwd", "egp", "try", "inr", "jpy", "chf",
        "د.ع",
    ];
    let digit = |c: Option<char>| c.is_some_and(char::is_numeric);
    let chars: Vec<char> = label.chars().filter(|c| !c.is_whitespace()).collect();
    let by_sign = chars.iter().enumerate().any(|(i, c)| {
        let before = i.checked_sub(1).and_then(|i| chars.get(i)).copied();
        SIGNS.contains(c) && (digit(before) || digit(chars.get(i + 1).copied()))
    });
    let words = split(label);
    let number = |word: Option<&String>| digit(word.and_then(|word| word.chars().next()));
    by_sign
        || words.iter().enumerate().any(|(i, word)| {
            CODES.contains(&word.as_str())
                && (number(words.get(i + 1)) || i > 0 && number(words.get(i - 1)))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(label: &str) -> Option<Risk> {
        risk(label).map(|(risk, _)| risk)
    }

    #[test]
    fn risky_labels() {
        for (label, risk) in [
            ("Pay $49.00", Pay),
            ("Buy Now", Pay),
            ("PLACE YOUR ORDER", Pay),
            ("Order", Pay),
            ("Send money", Pay),
            ("Send", Send),
            ("Send Message…", Send),
            ("Post", Send),
            ("Reply all", Send),
            ("Delete", Delete),
            ("Move to Trash", Delete),
            ("Move to Bin", Delete),
            ("Don't Save", Delete),
            ("Don\u{2019}t Save", Delete),
            ("Cancel subscription", Delete),
            ("Allow", Grant),
            ("Install Software", Grant),
            ("Submit", Commit),
            ("Confirm", Commit),
            ("ادفع الآن", Pay),
            ("إرسال", Send),
            ("حذف", Delete),
            ("Löschen", Delete),
            ("Envoyer", Send),
        ] {
            assert_eq!(kind(label), Some(risk), "{label}");
        }
    }

    #[test]
    fn harmless_labels() {
        for label in [
            "Payroll",
            "Sender",
            "Undelete",
            "Order by date added",
            "Cancel",
            "Cancel sending",
            "Keep and don't delete",
            "Accept all cookies",
            "Open",
            "Bold",
            "Search",
            "Posts from last week",
            "",
            "…",
        ] {
            assert_eq!(kind(label), None, "{label}");
        }
    }

    #[test]
    fn prices() {
        for label in ["$49.00", "Pay 12 €", "IQD 5,000", "5000 IQD", "£3"] {
            assert!(has_price(label), "{label}");
        }
        for label in ["49", "$HOME", "try again", "USD", "Chapter 3"] {
            assert!(!has_price(label), "{label}");
        }
    }

    #[test]
    fn vague_labels() {
        assert!(is_vague("OK") && is_vague("Continue") && is_vague("Go ahead"));
        assert!(!is_vague("Open") && !is_vague("OK computer album"));
    }
}
