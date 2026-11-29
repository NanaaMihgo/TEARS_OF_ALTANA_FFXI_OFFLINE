use crate::{
    error::{FormatError, FormatResult},
    io,
};

const MAX_PAIRS: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurvePoint {
    /// Observed normalized coordinate; property and time units are not assigned.
    pub coordinate: f32,
    pub value: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Type25Curve {
    /// Repeated coordinates are preserved in order; interpolation is not inferred.
    pub points: Vec<CurvePoint>,
    pub padding_bytes: usize,
}

/// Read bounded type-25 payload pairs. The observed population starts at 0,
/// ends at 1 and is nondecreasing; an odd point count has one zero alignment pair.
pub fn parse_type25_curve(payload: &[u8]) -> FormatResult<Type25Curve> {
    if payload.len() < 16 || !payload.len().is_multiple_of(16) || payload.len() / 8 > MAX_PAIRS {
        return Err(FormatError::InvalidEffect("invalid curve pair count/span"));
    }
    let mut points = Vec::with_capacity(payload.len() / 8);
    for at in (0..payload.len()).step_by(8) {
        let coordinate = io::f32_at(payload, at)?;
        let value = io::f32_at(payload, at + 4)?;
        if !coordinate.is_finite() || !(0. ..=1.).contains(&coordinate) || !value.is_finite() {
            return Err(FormatError::InvalidEffect(
                "nonfinite/out-of-range curve pair",
            ));
        }
        points.push(CurvePoint { coordinate, value });
    }
    let padding_bytes = if points.len() > 2
        && payload[payload.len() - 8..].iter().all(|b| *b == 0)
        && points.last()
            == Some(&CurvePoint {
                coordinate: 0.,
                value: 0.,
            })
        && points[points.len() - 2].coordinate == 1.
    {
        points.pop();
        8
    } else {
        0
    };
    if points[0].coordinate != 0.
        || points.last().unwrap().coordinate != 1.
        || points.windows(2).any(|p| p[0].coordinate > p[1].coordinate)
    {
        return Err(FormatError::InvalidEffect(
            "unordered or incomplete normalized curve",
        ));
    }
    Ok(Type25Curve {
        points,
        padding_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(values: &[[f32; 2]]) -> Vec<u8> {
        values
            .iter()
            .flatten()
            .flat_map(|v| v.to_le_bytes())
            .collect()
    }

    #[test]
    fn retains_duplicate_coordinates_signed_values_and_one_alignment_pair() {
        let curve =
            parse_type25_curve(&pairs(&[[0., -2.], [0., 3.], [0.5, 64.], [1., -0.01]])).unwrap();
        assert_eq!(curve.points.len(), 4);
        assert_eq!(
            curve.points[0],
            CurvePoint {
                coordinate: 0.,
                value: -2.
            }
        );
        assert_eq!(
            curve.points[1],
            CurvePoint {
                coordinate: 0.,
                value: 3.
            }
        );
        assert_eq!(curve.padding_bytes, 0);
        let curve =
            parse_type25_curve(&pairs(&[[0., 0.], [0.5, 0.2], [1., 0.1], [0., 0.]])).unwrap();
        assert_eq!(curve.points.len(), 3);
        assert_eq!(curve.padding_bytes, 8);
    }

    #[test]
    fn rejects_bad_bounds_values_order_and_extra_padding() {
        for values in [
            vec![[0., 0.]],
            vec![[0.1, 0.], [1., 1.]],
            vec![[0., 0.], [0.9, 1.]],
            vec![[0., 0.], [0.8, 1.], [0.7, 2.], [1., 1.]],
            vec![[0., 0.], [1., f32::NAN]],
            vec![[0., 0.], [1., f32::INFINITY]],
            vec![[0., 0.], [f32::NAN, 1.]],
            vec![[0., 0.], [2., 1.]],
            vec![[0., 0.], [1., 1.], [0., 0.], [0., 0.]],
            vec![[0., 0.], [0.5, 0.2], [1., 0.1]],
            vec![[0., 0.], [0.5, 0.2], [1., 0.1], [-0., 0.]],
        ] {
            assert!(parse_type25_curve(&pairs(&values)).is_err());
        }
        let mut bytes = pairs(&[[0., 0.], [1., 1.]]);
        bytes.push(0);
        assert!(parse_type25_curve(&bytes).is_err());
        let values = (0..MAX_PAIRS)
            .map(|i| [i as f32 / (MAX_PAIRS - 1) as f32, -1.])
            .collect::<Vec<_>>();
        assert_eq!(
            parse_type25_curve(&pairs(&values)).unwrap().points.len(),
            MAX_PAIRS
        );
        bytes = pairs(&values);
        bytes.extend_from_slice(&[0; 8]);
        assert!(parse_type25_curve(&bytes).is_err());
    }
}
