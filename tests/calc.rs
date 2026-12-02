use scterra::calc::{calculate, format_calculation};

#[test]
fn evaluates_the_original_address_bar_examples() {
    for (input, expected) in [
        ("7*8", "56"),
        ("7 x 8", "56"),
        ("7×8÷2", "28"),
        ("1+2*3", "7"),
        ("(1+2)*3", "9"),
        ("10/4", "2.5"),
        ("0.1+0.2", "0.3"),
        ("2^10", "1024"),
        ("2**3**2", "512"),
        ("-2^2", "-4"),
        ("10 % 3", "1"),
        ("1,000*3", "3000"),
        ("5*3=", "15"),
        ("sqrt(16)", "4"),
        ("sqrt 16", "4"),
        ("2pi", "6.28318530718"),
        ("log(1000)", "3"),
        ("ln(e)", "1"),
        ("3(4+1)", "15"),
        ("1/0", "∞"),
        ("10^20", "1e20"),
        ("1/3", "0.333333333333"),
        ("round(-1.5)", "-1"),
        ("1e-15/2", "5e-16"),
    ] {
        assert_eq!(
            calculate(input).map(format_calculation).as_deref(),
            Some(expected),
            "{input}"
        );
    }
}

#[test]
fn leaves_searches_and_addresses_alone() {
    for input in [
        "42",
        "-5",
        "pi",
        "e",
        "(5)",
        "weather 2+2 today",
        "github.com",
        "192.168.1.1",
        "7*",
        "1,5+2",
        "x",
        "foo(2)",
        "",
        "0/0",
    ] {
        assert_eq!(calculate(input), None, "{input}");
    }
}
