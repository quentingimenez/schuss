//! The `GeoJSON` feature collections of `OpenSkiMap`, read as a stream: one feature at a time, so
//! that a file of several gigabytes never sits whole in memory.

use std::fmt;
use std::io::BufRead;

use serde::Deserialize;
use serde::de::{DeserializeSeed, Deserializer, Error, IgnoredAny, MapAccess, SeqAccess, Visitor};

/// A feature of `OpenSkiMap`: a ski area, a run or a lift.
#[derive(Deserialize)]
pub(crate) struct Feature {
    pub(crate) properties: Properties,
    pub(crate) geometry: Option<Geometry>,
}

/// The properties of a ski area, a run or a lift that the bundle reads; it skips the others
/// (`src/SkiArea.ts`, `src/Run.ts` and `src/Lift.ts` of `russellporter/openskidata-format`).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Properties {
    pub(crate) id: String,
    pub(crate) name: Option<String>,
    pub(crate) r#ref: Option<String>,
    pub(crate) status: Option<String>,
    #[serde(default)]
    pub(crate) ski_areas: Vec<Feature>,
    #[serde(default)]
    pub(crate) uses: Vec<String>,
    pub(crate) difficulty: Option<String>,
    pub(crate) lift_type: Option<String>,
    pub(crate) oneway: Option<bool>,
    pub(crate) occupancy: Option<serde_json::Number>,
    pub(crate) duration: Option<f64>,
    pub(crate) bubble: Option<bool>,
    pub(crate) heating: Option<bool>,
}

/// A geometry of `OpenSkiMap`: the bundle reads lines, and skips the coordinates of the others.
#[derive(Deserialize)]
#[serde(tag = "type", content = "coordinates")]
pub(crate) enum Geometry {
    LineString(Vec<Vec<f64>>),
    MultiLineString(Vec<Vec<Vec<f64>>>),
    Point(IgnoredAny),
    Polygon(IgnoredAny),
    MultiPolygon(IgnoredAny),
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
        while let Some(feature) = seq.next_element()? {
            (self.0)(feature);
        }
        Ok(())
    }
}
