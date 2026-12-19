use std::ops::Mul;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matrix {
    pub rows: [[f64; 3]; 3],
}

impl Matrix {
    pub const IDENTITY: Self = Self {
        rows: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    };

    pub const fn of_rows(rows: [[f64; 3]; 3]) -> Self {
        Self { rows }
    }

    pub const fn of_columns(columns: [[f64; 3]; 3]) -> Self {
        Self {
            rows: [
                [columns[0][0], columns[1][0], columns[2][0]],
                [columns[0][1], columns[1][1], columns[2][1]],
                [columns[0][2], columns[1][2], columns[2][2]],
            ],
        }
    }

    pub fn determinant(self) -> f64 {
        let [a, b, c] = self.rows;

        a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
            + a[2] * (b[0] * c[1] - b[1] * c[0])
    }

    pub fn inverse(self) -> Option<Self> {
        let [a, b, c] = self.rows;
        let determinant = self.determinant();

        if !determinant.is_normal() {
            return None;
        }

        let cofactors = [
            [
                b[1] * c[2] - b[2] * c[1],
                a[2] * c[1] - a[1] * c[2],
                a[1] * b[2] - a[2] * b[1],
            ],
            [
                b[2] * c[0] - b[0] * c[2],
                a[0] * c[2] - a[2] * c[0],
                a[2] * b[0] - a[0] * b[2],
            ],
            [
                b[0] * c[1] - b[1] * c[0],
                a[1] * c[0] - a[0] * c[1],
                a[0] * b[1] - a[1] * b[0],
            ],
        ];

        Some(Self {
            rows: cofactors.map(|row| row.map(|cofactor| cofactor / determinant)),
        })
    }

    pub fn scaling_columns(self, by: [f64; 3]) -> Self {
        Self {
            rows: self
                .rows
                .map(|row| [row[0] * by[0], row[1] * by[1], row[2] * by[2]]),
        }
    }
}

impl Mul<[f64; 3]> for Matrix {
    type Output = [f64; 3];

    fn mul(self, vector: [f64; 3]) -> [f64; 3] {
        self.rows
            .map(|row| row[0] * vector[0] + row[1] * vector[1] + row[2] * vector[2])
    }
}

impl Mul for Matrix {
    type Output = Self;

    fn mul(self, right: Self) -> Self {
        let columns = [0, 1, 2].map(|column| {
            self * [
                right.rows[0][column],
                right.rows[1][column],
                right.rows[2][column],
            ]
        });

        Self::of_columns(columns)
    }
}

#[cfg(test)]
mod tests {
    use super::Matrix;

    fn close(left: Matrix, right: Matrix) -> bool {
        left.rows
            .iter()
            .flatten()
            .zip(right.rows.iter().flatten())
            .all(|(left, right)| (left - right).abs() < 1e-12)
    }

    const SKEWED: Matrix = Matrix::of_rows([[2.0, 1.0, 0.0], [0.5, 3.0, 1.0], [0.0, -1.0, 4.0]]);

    #[test]
    fn a_matrix_times_its_inverse_is_the_identity_either_way_round() {
        let inverse = SKEWED.inverse().expect("an inverse");

        assert!(close(SKEWED * inverse, Matrix::IDENTITY));
        assert!(close(inverse * SKEWED, Matrix::IDENTITY));
    }

    #[test]
    fn a_matrix_that_flattens_space_has_no_inverse() {
        let flat = Matrix::of_rows([[1.0, 2.0, 3.0], [2.0, 4.0, 6.0], [0.0, 1.0, 0.0]]);

        assert_eq!(flat.inverse(), None);
    }

    #[test]
    fn rows_multiply_a_vector_and_columns_are_what_the_axes_become() {
        let columns = Matrix::of_columns([[1.0, 2.0, 3.0], [4.0, 5.0, 6.0], [7.0, 8.0, 9.0]]);

        assert_eq!(columns * [1.0, 0.0, 0.0], [1.0, 2.0, 3.0]);
        assert_eq!(columns * [0.0, 0.0, 1.0], [7.0, 8.0, 9.0]);
        assert_eq!(SKEWED * [1.0, 1.0, 1.0], [3.0, 4.5, 3.0]);
    }

    #[test]
    fn a_product_applies_the_right_hand_matrix_first() {
        let swaps = Matrix::of_rows([[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]);
        let vector = [1.0, 2.0, 3.0];

        assert_eq!((SKEWED * swaps) * vector, SKEWED * (swaps * vector));
        assert_ne!((SKEWED * swaps) * vector, (swaps * SKEWED) * vector);
    }
}
