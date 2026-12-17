//! The `GeoJSON` feature collections of `OpenSkiMap`, read as a stream: one feature at a time, so
//! that a file of several gigabytes never sits whole in memory.

use std::fmt;
use std::io::BufRead;

use serde::de::{DeserializeSeed, Deserializer, Error, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Number, Value};

/// A feature of `OpenSkiMap` as it is written: a ski area, a run, a lift, or anything else. Nothing
/// in it is trusted: an odd value is read as one, never as a failure of the whole file
/// (`src/SkiArea.ts`, `src/Run.ts` and `src/Lift.ts` of `russellporter/openskidata-format`).
pub(crate) struct Feature {
    properties: Map<String, Value>,
    geometry: Value,
}

impl Feature {
    /// The feature of an item of `features`: without properties when it has no object of them.
    fn new(item: Value) -> Self {
        let Value::Object(mut feature) = item else {
            return Self {
                properties: Map::new(),
                geometry: Value::Null,
            };
        };
        let properties = match feature.remove("properties") {
            Some(Value::Object(properties)) => properties,
            _ => Map::new(),
        };
        let geometry = feature.remove("geometry").unwrap_or(Value::Null);
        Self {
            properties,
            geometry,
        }
    }

    /// Its id, or the JSON of the id that is no text, `null` when it has none.
    pub(crate) fn id(&self) -> Result<&str, String> {
        match self.properties.get("id") {
            Some(Value::String(id)) => Ok(id),
            other => Err(other.unwrap_or(&Value::Null).to_string()),
        }
    }

    /// Whether one of its ski areas has the id `area`.
    pub(crate) fn belongs_to(&self, area: &str) -> bool {
        let areas = self.properties.get("skiAreas").and_then(Value::as_array);
        areas.is_some_and(|areas| {
            areas
                .iter()
                .any(|a| a.pointer("/properties/id").and_then(Value::as_str) == Some(area))
        })
    }

    /// Its property `key`, `None` when it is missing or `null`, or why it is no `kind`.
    fn property<'a, T>(
        &'a self,
        key: &str,
        kind: &str,
        read: impl Fn(&'a Value) -> Option<T>,
    ) -> Result<Option<T>, String> {
        match self.properties.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(value) => read(value)
                .map(Some)
                .ok_or_else(|| format!("its {key} is not {kind}")),
        }
    }

    /// Its text `key`.
    pub(crate) fn text(&self, key: &str) -> Result<Option<&str>, String> {
        self.property(key, "a text", Value::as_str)
    }

    /// Its boolean `key`.
    pub(crate) fn boolean(&self, key: &str) -> Result<Option<bool>, String> {
        self.property(key, "a boolean", Value::as_bool)
    }

    /// Its number `key`.
    pub(crate) fn number(&self, key: &str) -> Result<Option<&Number>, String> {
        self.property(key, "a number", Value::as_number)
    }

    /// Its list of texts `key`, empty when it is missing or `null`.
    pub(crate) fn texts(&self, key: &str) -> Result<Vec<&str>, String> {
        let texts = self.property(key, "a list of texts", |value| {
            value.as_array()?.iter().map(Value::as_str).collect()
        })?;
        Ok(texts.unwrap_or_default())
    }

    /// Its geometry, `null` when it has none.
    pub(crate) fn geometry(&self) -> &Value {
        &self.geometry
    }
}

/// Calls `each` with every feature of the collection in `input`, in order, then drops it.
pub(crate) fn features(input: impl BufRead, each: impl FnMut(Feature)) -> Result<(), String> {
    let mut reader = serde_json::Deserializer::from_reader(input);
    let read = Collection(each).deserialize(&mut reader);
    read.and_then(|()| reader.end())
        .map_err(|error| error.to_string())
}

/// A feature collection: an object whose `features` go to the callback one at a time.
struct Collection<F>(F);

impl<'de, F: FnMut(Feature)> DeserializeSeed<'de> for Collection<F> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_map(self)
    }
}

impl<'de, F: FnMut(Feature)> Visitor<'de> for Collection<F> {
    type Value = ();

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a feature collection")
    }

    fn visit_map<A: MapAccess<'de>>(mut self, mut map: A) -> Result<(), A::Error> {
        let mut found = false;
        while let Some(key) = map.next_key::<String>()? {
            if key == "features" {
                // JSON.parse would keep the last of them only: neither is the collection.
                if found {
                    return Err(A::Error::custom("the key features is twice"));
                }
                map.next_value_seed(Features(&mut self.0))?;
                found = true;
            } else {
                map.next_value::<IgnoredAny>()?;
            }
        }
        found
            .then_some(())
            .ok_or_else(|| A::Error::custom("no features"))
    }
}

/// The `features` of a collection.
struct Features<'a, F>(&'a mut F);

impl<'de, F: FnMut(Feature)> DeserializeSeed<'de> for Features<'_, F> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_seq(self)
    }
}

impl<'de, F: FnMut(Feature)> Visitor<'de> for Features<'_, F> {
    type Value = ();

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("an array of features")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        while let Some(item) = seq.next_element()? {
            (self.0)(Feature::new(item));
        }
        Ok(())
    }
}
