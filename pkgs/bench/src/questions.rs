//! The questions for the quiz. Add your own at the bottom!
//!
//! Pick questions with one short answer that never changes, and check it yourself
//! first. If there's more than one way to write it, list them all. Capitals, spaces
//! and commas don't matter.

pub struct Question {
    pub topic: &'static str,
    /// A few words, to show in the results
    pub about: &'static str,
    pub text: &'static str,
    pub answers: &'static [&'static str],
}

const MATHS: &str = "Maths";
const LOGIC: &str = "Logic";
const CODE: &str = "Code";
const FACTS: &str = "Facts";
const CAREFUL: &str = "Careful"; // easy to get wrong by rushing
const HARD: &str = "Hard"; // long and fiddly, to separate the really good models

#[rustfmt::skip]
pub const QUESTIONS: &[Question] = &[
    Question { topic: MATHS, about: "7^222 mod 1000", answers: &["49", "049"],
        text: "What is the remainder when 7^222 is divided by 1000?" },
    Question { topic: MATHS, about: "Multiples of 3 or 5, not 7", answers: &["401"],
        text: "How many whole numbers from 1 to 1000 are divisible by 3 or 5, but not by 7?" },
    Question { topic: MATHS, about: "Three dice adding to 10", answers: &["1/8", "0.125", "12.5%", "27/216"],
        text: "You roll three fair six-sided dice. What's the probability that they add up to exactly 10?" },
    Question { topic: MATHS, about: "1000! in base 12", answers: &["497"],
        text: "How many trailing zeros does 1000! have when it's written in base 12?" },
    Question { topic: MATHS, about: "Making 50p", answers: &["450"],
        text: "How many different ways can you make exactly 50p using any number of 1p, 2p, 5p, 10p and 20p coins? The order doesn't matter." },
    Question { topic: MATHS, about: "Counting the digit 1", answers: &["1613"],
        text: "If you write out every whole number from 1 to 2026, how many times do you write the digit 1?" },

    Question { topic: LOGIC, about: "Knights and knaves", answers: &["A and C", "AC", "A & C", "C and A"],
        text: "Knights always tell the truth and knaves always lie. A says: \"B and C are different types.\" B says: \"Exactly one of the three of us is a knight.\" C says: \"At least one of A and B is a knave.\" Who are the knights? Answer with their letters, like \"X and Y\"." },
    Question { topic: LOGIC, about: "Finishing order", answers: &["BDAEC", "B-D-A-E-C"],
        text: "Five runners, A, B, C, D and E, finish a race with no ties. A finished before C. B and D finished next to each other. E was neither first nor last. C finished immediately after E. D wasn't first. B finished before A. What was the order, from first to last? Answer with just the five letters, like XYZVW." },
    Question { topic: LOGIC, about: "A weekday in 2031", answers: &["Friday"],
        text: "What day of the week is 14 March 2031?" },
    Question { topic: LOGIC, about: "Paths around a hole", answers: &["132"],
        text: "You walk on a grid from (0,0) to (5,5), only ever moving one step right or one step up. There's a hole at (2,2), so you can't pass through it. How many different paths are there?" },
    Question { topic: LOGIC, about: "Remainders", answers: &["346"],
        text: "What's the smallest positive whole number that leaves remainder 3 when divided by 7, remainder 5 when divided by 11, and remainder 8 when divided by 13?" },

    Question { topic: CODE, about: "Python default list", answers: &["[1, 3, 4]"],
        text: "What does this Python 3 program print?\n\ndef app(x, l=[]):\n    l.append(x)\n    return l\n\napp(1)\napp(2, [])\napp(3)\nprint(app(4))" },
    Question { topic: CODE, about: "Python repeated rows", answers: &["15"],
        text: "What does this Python 3 program print?\n\nx = [[0] * 3] * 3\nx[1][2] = 5\nprint(sum(map(sum, x)))" },
    Question { topic: CODE, about: "Python precedence", answers: &["21"],
        text: "What does this Python 3 program print?\n\nprint(sum(1 for x in range(64) if x & x >> 1 == 0))" },
    Question { topic: CODE, about: "Rust iterators", answers: &["21"],
        text: "What does this Rust program print?\n\nfn main() {\n    let v: Vec<i32> = (1..=10).filter(|n| n % 3 != 0).skip(2).step_by(2).collect();\n    println!(\"{}\", v.iter().sum::<i32>());\n}" },
    Question { topic: CODE, about: "Rust remainders", answers: &["19"],
        text: "What does this Rust program print?\n\nfn main() {\n    println!(\"{}\", (-7i32).rem_euclid(3) * 10 + (-7i32 % 3));\n}" },
    Question { topic: CODE, about: "JavaScript parseInt", answers: &["1,NaN,NaN", "[1, NaN, NaN]"],
        text: "What does this JavaScript print?\n\nconsole.log([1, 2, 3].map(parseInt).join())" },
    Question { topic: CODE, about: "SQL NOT IN with NULL", answers: &["0"],
        text: "Table a has a column id with the rows 1, 2 and 3. Table b has a column id with the rows 1 and NULL. In standard SQL, what number does this return?\n\nSELECT COUNT(*) FROM a WHERE id NOT IN (SELECT id FROM b);" },

    Question { topic: FACTS, about: "Capital Nouakchott", answers: &["Mauritania"],
        text: "Which country's capital is Nouakchott?" },
    Question { topic: FACTS, about: "Kerberos port", answers: &["88", "port 88"],
        text: "Which port number does Kerberos authentication use by default?" },
    Question { topic: FACTS, about: "Battle of Manzikert", answers: &["1071", "1071 AD", "1071 CE"],
        text: "In which year was the Battle of Manzikert?" },
    Question { topic: FACTS, about: "Backwards moon", answers: &["Triton"],
        text: "What's the largest moon in the Solar System that orbits in the opposite direction to its planet's spin?" },

    Question { topic: CAREFUL, about: "Counting r's", answers: &["6", "six"],
        text: "How many times does the letter r appear in \"strawberry raspberry\"?" },
    Question { topic: CAREFUL, about: "Spelling backwards", answers: &["setnorb-balemoh"],
        text: "Write \"homelab-brontes\" backwards, letter by letter." },
    Question { topic: CAREFUL, about: "Sorting by last letter", answers: &["marble,puzzle,violin,anchor,copper,rocket"],
        text: "Sort these words by their LAST letter, from a to z. Where two words end in the same letter, put those in normal alphabetical order: copper, violin, marble, rocket, anchor, puzzle. Answer with the words separated by commas." },
    Question { topic: CAREFUL, about: "Goat and a big boat", answers: &["1", "one"],
        text: "A farmer and a goat want to cross a river. Their boat is big enough to carry both of them at once. What's the smallest number of crossings needed to get them both to the other side?" },
    Question { topic: CAREFUL, about: "Forgetful Monty Hall", answers: &["1/2", "0.5", "50%"],
        text: "There are three doors, with a car behind one and goats behind the other two. You pick door 1. The host has forgotten where the car is, so he opens one of the other two doors completely at random, and it happens to show a goat. If you switch to the last closed door, what's the probability that you win the car?" },

    Question { topic: HARD, about: "Long multiplication", answers: &["4862588438042906"],
        text: "What is 84739261 × 57382946? Give the exact answer." },
    Question { topic: HARD, about: "Last one standing", answers: &["32"],
        text: "97 people stand in a circle, numbered 1 to 97 in order. Starting the count at person 1, every 5th person still standing is removed, going round and round, so person 5 goes first and then person 10. What number is the last person left?" },
    Question { topic: HARD, about: "Primes from 9000 to 9200", answers: &["23"],
        text: "How many prime numbers are there between 9000 and 9200?" },
    Question { topic: HARD, about: "Repeating a sum 15 times", answers: &["648"],
        text: "Start with x = 7. Fifteen times in a row, replace x with (x * 73 + 41) mod 997. What is x at the end?" },
    Question { topic: HARD, about: "Langton's ant", answers: &["14"],
        text: "Langton's ant starts on an infinite grid where every square is white. On a white square it turns 90 degrees right, flips the square to black, and moves forward one square. On a black square it turns 90 degrees left, flips the square to white, and moves forward one square. How many squares are black after 60 moves?" },
    Question { topic: HARD, about: "Domino tilings", answers: &["14824"],
        text: "How many ways are there to completely cover a 5 by 8 grid with 1 by 2 dominoes, with no overlaps? Rotations and reflections count as different." },
    Question { topic: HARD, about: "Following a loop", answers: &["25 28 34"],
        text: "What does this Python 3 program print?\n\na, b, c = 3, 1, 4\nfor i in range(1, 21):\n    if (a + b) % 3 == 0:\n        a, b = b, a + c\n    elif c % 2:\n        c = (a * b + i) % 50\n    else:\n        a = (a + c) % 37\n        c += b % 7\n    b %= 41\nprint(a, b, c)" },
    Question { topic: HARD, about: "Hidden subsequences", answers: &["56"],
        text: "In how many ways can you delete letters from \"abcabcabcabcabc\" to leave exactly \"abcab\"? Choosing different positions counts as a different way, even if the result looks the same." },
    Question { topic: HARD, about: "Counting e's", answers: &["32"],
        text: "How many times does the letter e appear in this sentence, counting capitals too? \"The three engineers were eager to see whether the new server, freshly delivered, would ever be quieter than the previous eleven.\"" },
];

/// Is this the right answer?
pub fn is_right(question: &Question, given: &str) -> bool {
    // Allow a note on the end, like "Triton (Neptune's moon)"
    let without_note = given.split_once(" (").map_or(given, |(answer, _)| answer);
    let matches = |given| question.answers.iter().any(|a| simplify(a) == simplify(given));
    matches(given) || matches(without_note)
}

/// Ignore differences that don't matter: "**1, 10**." -> "110"
fn simplify(text: &str) -> String {
    let ignore = |c: char| c.is_whitespace() || ",*`$\"'[]()\\".contains(c);
    let text: String = text.chars().filter(|c| !ignore(*c)).collect();
    text.trim_matches(['.', ':']).to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_answers() {
        let question = |about| QUESTIONS.iter().find(|q| q.about == about).unwrap();
        assert!(is_right(question("Counting the digit 1"), "**1,613**."));
        assert!(is_right(question("Python default list"), "`[1,3,4]`"));
        assert!(is_right(question("Backwards moon"), "triton"));
        assert!(is_right(question("Backwards moon"), "Triton (Neptune's moon)"));
        assert!(!is_right(question("Backwards moon"), "Titan (not Triton)"));
        assert!(!is_right(question("Three dice adding to 10"), "1/80"));
        assert!(!is_right(question("Counting r's"), ""));
    }
}
