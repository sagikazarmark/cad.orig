use serde::Deserialize;
use serde_json::{Number, Value, from_str, from_value};

#[derive(Debug, Deserialize)]
struct Envelope<T> {
    id: u32,
    #[serde(flatten)]
    event: Event<T>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind")]
enum Event<T> {
    Reading { sample: T },
}

#[derive(Deserialize)]
struct Direct {
    sample: f64,
}

fn main() {
    let precision = cfg!(any(feature = "forms", feature = "precision"));
    for token in ["1", "0.1", "0.10"] {
        let text = format!(r#"{{"id":7,"kind":"Reading","sample":{token}}}"#);
        let expected = token.parse::<f64>().unwrap();
        assert_eq!(from_str::<Direct>(&text).unwrap().sample, expected);
        let direct = from_str::<Envelope<f64>>(&text);
        let via_value = from_value::<Envelope<f64>>(from_str::<Value>(&text).unwrap());
        println!("{token}: direct={direct:?} via Value={via_value:?}");
        for (result, fails) in [
            (direct, precision && token != "1"),
            (via_value, precision && token == "0.10"),
        ] {
            if fails {
                assert!(
                    result
                        .unwrap_err()
                        .to_string()
                        .contains("map, expected f64")
                );
            } else {
                let Event::Reading { sample } = result.unwrap().event;
                assert_eq!(sample, expected);
            }
        }
        let message = from_str::<Envelope<Number>>(&text).unwrap();
        assert_eq!(message.id, 7);
        let Event::Reading { sample } = message.event;
        assert_eq!(sample.as_f64(), Some(expected));
    }
}
