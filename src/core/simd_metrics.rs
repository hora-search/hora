use crate::core::calc::same_dimension;
#[cfg(feature = "simd")]
use packed_simd::{f32x16, f64x8};

pub trait SIMDOptmized<T = Self> {
    fn dot_product(a: &[T], b: &[T]) -> Result<T, &'static str>;
    fn manhattan_distance(a: &[T], b: &[T]) -> Result<T, &'static str>;
    fn euclidean_distance(a: &[T], b: &[T]) -> Result<T, &'static str>;
}

#[cfg(all(
    not(feature = "simd"),
    not(feature = "no_std"),
    any(target_arch = "x86", target_arch = "x86_64")
))]
mod x86_avx2 {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::*;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::*;

    #[inline]
    #[target_feature(enable = "avx2")]
    unsafe fn hsum256_ps(v: __m256) -> f32 {
        let hi = _mm256_extractf128_ps(v, 1);
        let lo = _mm256_castps256_ps128(v);
        let sum128 = _mm_add_ps(lo, hi);
        let shuf = _mm_movehdup_ps(sum128);
        let sums = _mm_add_ps(sum128, shuf);
        let shuf2 = _mm_movehl_ps(shuf, sums);
        _mm_cvtss_f32(_mm_add_ss(sums, shuf2))
    }

    #[inline]
    #[target_feature(enable = "avx2")]
    unsafe fn hsum256_pd(v: __m256d) -> f64 {
        let hi = _mm256_extractf128_pd(v, 1);
        let lo = _mm256_castpd256_pd128(v);
        let sum128 = _mm_add_pd(lo, hi);
        let shuf = _mm_unpackhi_pd(sum128, sum128);
        _mm_cvtsd_f64(_mm_add_sd(sum128, shuf))
    }

    #[target_feature(enable = "avx2", enable = "fma")]
    pub unsafe fn dot_f32(a: &[f32], b: &[f32]) -> f32 {
        let n = a.len();
        let ap = a.as_ptr();
        let bp = b.as_ptr();
        let mut i = 0usize;

        let mut acc0 = _mm256_setzero_ps();
        let mut acc1 = _mm256_setzero_ps();
        let mut acc2 = _mm256_setzero_ps();
        let mut acc3 = _mm256_setzero_ps();

        while i + 32 <= n {
            acc0 = _mm256_fmadd_ps(_mm256_loadu_ps(ap.add(i)), _mm256_loadu_ps(bp.add(i)), acc0);
            acc1 = _mm256_fmadd_ps(
                _mm256_loadu_ps(ap.add(i + 8)),
                _mm256_loadu_ps(bp.add(i + 8)),
                acc1,
            );
            acc2 = _mm256_fmadd_ps(
                _mm256_loadu_ps(ap.add(i + 16)),
                _mm256_loadu_ps(bp.add(i + 16)),
                acc2,
            );
            acc3 = _mm256_fmadd_ps(
                _mm256_loadu_ps(ap.add(i + 24)),
                _mm256_loadu_ps(bp.add(i + 24)),
                acc3,
            );
            i += 32;
        }

        let mut acc = _mm256_add_ps(_mm256_add_ps(acc0, acc1), _mm256_add_ps(acc2, acc3));
        while i + 8 <= n {
            acc = _mm256_fmadd_ps(_mm256_loadu_ps(ap.add(i)), _mm256_loadu_ps(bp.add(i)), acc);
            i += 8;
        }

        let mut sum = hsum256_ps(acc);
        while i < n {
            sum = (*ap.add(i)).mul_add(*bp.add(i), sum);
            i += 1;
        }
        sum
    }

    #[target_feature(enable = "avx2", enable = "fma")]
    pub unsafe fn euclidean_f32(a: &[f32], b: &[f32]) -> f32 {
        let n = a.len();
        let ap = a.as_ptr();
        let bp = b.as_ptr();
        let mut i = 0usize;

        let mut acc0 = _mm256_setzero_ps();
        let mut acc1 = _mm256_setzero_ps();
        let mut acc2 = _mm256_setzero_ps();
        let mut acc3 = _mm256_setzero_ps();

        while i + 32 <= n {
            let d0 = _mm256_sub_ps(_mm256_loadu_ps(ap.add(i)), _mm256_loadu_ps(bp.add(i)));
            let d1 = _mm256_sub_ps(
                _mm256_loadu_ps(ap.add(i + 8)),
                _mm256_loadu_ps(bp.add(i + 8)),
            );
            let d2 = _mm256_sub_ps(
                _mm256_loadu_ps(ap.add(i + 16)),
                _mm256_loadu_ps(bp.add(i + 16)),
            );
            let d3 = _mm256_sub_ps(
                _mm256_loadu_ps(ap.add(i + 24)),
                _mm256_loadu_ps(bp.add(i + 24)),
            );
            acc0 = _mm256_fmadd_ps(d0, d0, acc0);
            acc1 = _mm256_fmadd_ps(d1, d1, acc1);
            acc2 = _mm256_fmadd_ps(d2, d2, acc2);
            acc3 = _mm256_fmadd_ps(d3, d3, acc3);
            i += 32;
        }

        let mut acc = _mm256_add_ps(_mm256_add_ps(acc0, acc1), _mm256_add_ps(acc2, acc3));
        while i + 8 <= n {
            let d = _mm256_sub_ps(_mm256_loadu_ps(ap.add(i)), _mm256_loadu_ps(bp.add(i)));
            acc = _mm256_fmadd_ps(d, d, acc);
            i += 8;
        }

        let mut sum = hsum256_ps(acc);
        while i < n {
            let d = *ap.add(i) - *bp.add(i);
            sum = d.mul_add(d, sum);
            i += 1;
        }
        sum
    }

    #[target_feature(enable = "avx2")]
    pub unsafe fn manhattan_f32(a: &[f32], b: &[f32]) -> f32 {
        let n = a.len();
        let ap = a.as_ptr();
        let bp = b.as_ptr();
        let sign_mask = _mm256_set1_ps(-0.0f32);
        let mut i = 0usize;

        let mut acc0 = _mm256_setzero_ps();
        let mut acc1 = _mm256_setzero_ps();
        let mut acc2 = _mm256_setzero_ps();
        let mut acc3 = _mm256_setzero_ps();

        while i + 32 <= n {
            let d0 = _mm256_andnot_ps(
                sign_mask,
                _mm256_sub_ps(_mm256_loadu_ps(ap.add(i)), _mm256_loadu_ps(bp.add(i))),
            );
            let d1 = _mm256_andnot_ps(
                sign_mask,
                _mm256_sub_ps(
                    _mm256_loadu_ps(ap.add(i + 8)),
                    _mm256_loadu_ps(bp.add(i + 8)),
                ),
            );
            let d2 = _mm256_andnot_ps(
                sign_mask,
                _mm256_sub_ps(
                    _mm256_loadu_ps(ap.add(i + 16)),
                    _mm256_loadu_ps(bp.add(i + 16)),
                ),
            );
            let d3 = _mm256_andnot_ps(
                sign_mask,
                _mm256_sub_ps(
                    _mm256_loadu_ps(ap.add(i + 24)),
                    _mm256_loadu_ps(bp.add(i + 24)),
                ),
            );
            acc0 = _mm256_add_ps(acc0, d0);
            acc1 = _mm256_add_ps(acc1, d1);
            acc2 = _mm256_add_ps(acc2, d2);
            acc3 = _mm256_add_ps(acc3, d3);
            i += 32;
        }

        let mut acc = _mm256_add_ps(_mm256_add_ps(acc0, acc1), _mm256_add_ps(acc2, acc3));
        while i + 8 <= n {
            let d = _mm256_andnot_ps(
                sign_mask,
                _mm256_sub_ps(_mm256_loadu_ps(ap.add(i)), _mm256_loadu_ps(bp.add(i))),
            );
            acc = _mm256_add_ps(acc, d);
            i += 8;
        }

        let mut sum = hsum256_ps(acc);
        while i < n {
            sum += (*ap.add(i) - *bp.add(i)).abs();
            i += 1;
        }
        sum
    }

    #[target_feature(enable = "avx2", enable = "fma")]
    pub unsafe fn dot_f64(a: &[f64], b: &[f64]) -> f64 {
        let n = a.len();
        let ap = a.as_ptr();
        let bp = b.as_ptr();
        let mut i = 0usize;

        let mut acc0 = _mm256_setzero_pd();
        let mut acc1 = _mm256_setzero_pd();
        let mut acc2 = _mm256_setzero_pd();
        let mut acc3 = _mm256_setzero_pd();

        while i + 16 <= n {
            acc0 = _mm256_fmadd_pd(_mm256_loadu_pd(ap.add(i)), _mm256_loadu_pd(bp.add(i)), acc0);
            acc1 = _mm256_fmadd_pd(
                _mm256_loadu_pd(ap.add(i + 4)),
                _mm256_loadu_pd(bp.add(i + 4)),
                acc1,
            );
            acc2 = _mm256_fmadd_pd(
                _mm256_loadu_pd(ap.add(i + 8)),
                _mm256_loadu_pd(bp.add(i + 8)),
                acc2,
            );
            acc3 = _mm256_fmadd_pd(
                _mm256_loadu_pd(ap.add(i + 12)),
                _mm256_loadu_pd(bp.add(i + 12)),
                acc3,
            );
            i += 16;
        }

        let mut acc = _mm256_add_pd(_mm256_add_pd(acc0, acc1), _mm256_add_pd(acc2, acc3));
        while i + 4 <= n {
            acc = _mm256_fmadd_pd(_mm256_loadu_pd(ap.add(i)), _mm256_loadu_pd(bp.add(i)), acc);
            i += 4;
        }

        let mut sum = hsum256_pd(acc);
        while i < n {
            sum = (*ap.add(i)).mul_add(*bp.add(i), sum);
            i += 1;
        }
        sum
    }

    #[target_feature(enable = "avx2", enable = "fma")]
    pub unsafe fn euclidean_f64(a: &[f64], b: &[f64]) -> f64 {
        let n = a.len();
        let ap = a.as_ptr();
        let bp = b.as_ptr();
        let mut i = 0usize;

        let mut acc0 = _mm256_setzero_pd();
        let mut acc1 = _mm256_setzero_pd();
        let mut acc2 = _mm256_setzero_pd();
        let mut acc3 = _mm256_setzero_pd();

        while i + 16 <= n {
            let d0 = _mm256_sub_pd(_mm256_loadu_pd(ap.add(i)), _mm256_loadu_pd(bp.add(i)));
            let d1 = _mm256_sub_pd(
                _mm256_loadu_pd(ap.add(i + 4)),
                _mm256_loadu_pd(bp.add(i + 4)),
            );
            let d2 = _mm256_sub_pd(
                _mm256_loadu_pd(ap.add(i + 8)),
                _mm256_loadu_pd(bp.add(i + 8)),
            );
            let d3 = _mm256_sub_pd(
                _mm256_loadu_pd(ap.add(i + 12)),
                _mm256_loadu_pd(bp.add(i + 12)),
            );
            acc0 = _mm256_fmadd_pd(d0, d0, acc0);
            acc1 = _mm256_fmadd_pd(d1, d1, acc1);
            acc2 = _mm256_fmadd_pd(d2, d2, acc2);
            acc3 = _mm256_fmadd_pd(d3, d3, acc3);
            i += 16;
        }

        let mut acc = _mm256_add_pd(_mm256_add_pd(acc0, acc1), _mm256_add_pd(acc2, acc3));
        while i + 4 <= n {
            let d = _mm256_sub_pd(_mm256_loadu_pd(ap.add(i)), _mm256_loadu_pd(bp.add(i)));
            acc = _mm256_fmadd_pd(d, d, acc);
            i += 4;
        }

        let mut sum = hsum256_pd(acc);
        while i < n {
            let d = *ap.add(i) - *bp.add(i);
            sum = d.mul_add(d, sum);
            i += 1;
        }
        sum
    }

    #[target_feature(enable = "avx2")]
    pub unsafe fn manhattan_f64(a: &[f64], b: &[f64]) -> f64 {
        let n = a.len();
        let ap = a.as_ptr();
        let bp = b.as_ptr();
        let sign_mask = _mm256_set1_pd(-0.0f64);
        let mut i = 0usize;

        let mut acc0 = _mm256_setzero_pd();
        let mut acc1 = _mm256_setzero_pd();
        let mut acc2 = _mm256_setzero_pd();
        let mut acc3 = _mm256_setzero_pd();

        while i + 16 <= n {
            let d0 = _mm256_andnot_pd(
                sign_mask,
                _mm256_sub_pd(_mm256_loadu_pd(ap.add(i)), _mm256_loadu_pd(bp.add(i))),
            );
            let d1 = _mm256_andnot_pd(
                sign_mask,
                _mm256_sub_pd(
                    _mm256_loadu_pd(ap.add(i + 4)),
                    _mm256_loadu_pd(bp.add(i + 4)),
                ),
            );
            let d2 = _mm256_andnot_pd(
                sign_mask,
                _mm256_sub_pd(
                    _mm256_loadu_pd(ap.add(i + 8)),
                    _mm256_loadu_pd(bp.add(i + 8)),
                ),
            );
            let d3 = _mm256_andnot_pd(
                sign_mask,
                _mm256_sub_pd(
                    _mm256_loadu_pd(ap.add(i + 12)),
                    _mm256_loadu_pd(bp.add(i + 12)),
                ),
            );
            acc0 = _mm256_add_pd(acc0, d0);
            acc1 = _mm256_add_pd(acc1, d1);
            acc2 = _mm256_add_pd(acc2, d2);
            acc3 = _mm256_add_pd(acc3, d3);
            i += 16;
        }

        let mut acc = _mm256_add_pd(_mm256_add_pd(acc0, acc1), _mm256_add_pd(acc2, acc3));
        while i + 4 <= n {
            let d = _mm256_andnot_pd(
                sign_mask,
                _mm256_sub_pd(_mm256_loadu_pd(ap.add(i)), _mm256_loadu_pd(bp.add(i))),
            );
            acc = _mm256_add_pd(acc, d);
            i += 4;
        }

        let mut sum = hsum256_pd(acc);
        while i < n {
            sum += (*ap.add(i) - *bp.add(i)).abs();
            i += 1;
        }
        sum
    }
}

#[cfg(not(feature = "simd"))]
macro_rules! portable_metrics_impl {
    ($type_id:ident, $dot_fn:ident, $manhat_fn:ident, $euclid_fn:ident) => {
        #[inline]
        fn $dot_fn(a: &[$type_id], b: &[$type_id]) -> $type_id {
            let a_chunks = a.chunks_exact(4);
            let b_chunks = b.chunks_exact(4);
            let a_rem = a_chunks.remainder();
            let b_rem = b_chunks.remainder();
            let mut acc = [0.0 as $type_id; 4];
            for (ac, bc) in a_chunks.zip(b_chunks) {
                acc[0] += ac[0] * bc[0];
                acc[1] += ac[1] * bc[1];
                acc[2] += ac[2] * bc[2];
                acc[3] += ac[3] * bc[3];
            }
            let mut sum = (acc[0] + acc[1]) + (acc[2] + acc[3]);
            for (&p, &q) in a_rem.iter().zip(b_rem) {
                sum += p * q;
            }
            -sum
        }

        #[inline]
        fn $manhat_fn(a: &[$type_id], b: &[$type_id]) -> $type_id {
            let a_chunks = a.chunks_exact(4);
            let b_chunks = b.chunks_exact(4);
            let a_rem = a_chunks.remainder();
            let b_rem = b_chunks.remainder();
            let mut acc = [0.0 as $type_id; 4];
            for (ac, bc) in a_chunks.zip(b_chunks) {
                acc[0] += (ac[0] - bc[0]).abs();
                acc[1] += (ac[1] - bc[1]).abs();
                acc[2] += (ac[2] - bc[2]).abs();
                acc[3] += (ac[3] - bc[3]).abs();
            }
            let mut sum = (acc[0] + acc[1]) + (acc[2] + acc[3]);
            for (&p, &q) in a_rem.iter().zip(b_rem) {
                sum += (p - q).abs();
            }
            sum
        }

        #[inline]
        fn $euclid_fn(a: &[$type_id], b: &[$type_id]) -> $type_id {
            let a_chunks = a.chunks_exact(4);
            let b_chunks = b.chunks_exact(4);
            let a_rem = a_chunks.remainder();
            let b_rem = b_chunks.remainder();
            let mut acc = [0.0 as $type_id; 4];
            for (ac, bc) in a_chunks.zip(b_chunks) {
                let d0 = ac[0] - bc[0];
                let d1 = ac[1] - bc[1];
                let d2 = ac[2] - bc[2];
                let d3 = ac[3] - bc[3];
                acc[0] += d0 * d0;
                acc[1] += d1 * d1;
                acc[2] += d2 * d2;
                acc[3] += d3 * d3;
            }
            let mut sum = (acc[0] + acc[1]) + (acc[2] + acc[3]);
            for (&p, &q) in a_rem.iter().zip(b_rem) {
                let d = p - q;
                sum += d * d;
            }
            sum
        }
    };
}

#[cfg(not(feature = "simd"))]
portable_metrics_impl!(
    f32,
    dot_f32_portable,
    manhattan_f32_portable,
    euclidean_f32_portable
);
#[cfg(not(feature = "simd"))]
portable_metrics_impl!(
    f64,
    dot_f64_portable,
    manhattan_f64_portable,
    euclidean_f64_portable
);

macro_rules! simd_optimized_impl {
    (
        $type_id:ident,
        $simd_type:ident,
        $size:expr,
        $simd_size:expr,
        $avx2_min:expr,
        $avx2_dot:ident,
        $avx2_manhat:ident,
        $avx2_euclid:ident,
        $port_dot:ident,
        $port_manhat:ident,
        $port_euclid:ident
    ) => {
        impl SIMDOptmized for $type_id {
            fn dot_product(a: &[$type_id], b: &[$type_id]) -> Result<$type_id, &'static str> {
                assert_eq!(a.len(), b.len());

                #[cfg(feature = $simd_size)]
                {
                    let size = a.len() - (a.len() % $size);
                    let c = a
                        .chunks_exact($size)
                        .map($simd_type::from_slice_unaligned)
                        .zip(b.chunks_exact($size).map($simd_type::from_slice_unaligned))
                        .map(|(a, b)| a * b)
                        .sum::<$simd_type>()
                        .sum();
                    let d: $type_id = a[size..].iter().zip(&b[size..]).map(|(p, q)| p * q).sum();
                    Ok(-(c + d))
                }
                #[cfg(not(feature = $simd_size))]
                {
                    #[cfg(all(
                        not(feature = "no_std"),
                        any(target_arch = "x86", target_arch = "x86_64")
                    ))]
                    {
                        if a.len() >= $avx2_min
                            && std::is_x86_feature_detected!("avx2")
                            && std::is_x86_feature_detected!("fma")
                        {
                            return Ok(-unsafe { x86_avx2::$avx2_dot(a, b) });
                        }
                    }

                    Ok($port_dot(a, b))
                }
            }

            fn manhattan_distance(
                a: &[$type_id],
                b: &[$type_id],
            ) -> Result<$type_id, &'static str> {
                assert_eq!(a.len(), b.len());

                #[cfg(feature = $simd_size)]
                {
                    let size = a.len() - (a.len() % $size);
                    let c = a
                        .chunks_exact($size)
                        .map($simd_type::from_slice_unaligned)
                        .zip(b.chunks_exact($size).map($simd_type::from_slice_unaligned))
                        .map(|(a, b)| (a - b).abs())
                        .sum::<$simd_type>()
                        .sum();
                    let d: $type_id = a[size..]
                        .iter()
                        .zip(&b[size..])
                        .map(|(p, q)| (p - q).abs())
                        .sum();
                    Ok(c + d)
                }

                #[cfg(not(feature = $simd_size))]
                {
                    #[cfg(all(
                        not(feature = "no_std"),
                        any(target_arch = "x86", target_arch = "x86_64")
                    ))]
                    {
                        if a.len() >= $avx2_min && std::is_x86_feature_detected!("avx2") {
                            return Ok(unsafe { x86_avx2::$avx2_manhat(a, b) });
                        }
                    }

                    Ok($port_manhat(a, b))
                }
            }

            fn euclidean_distance(
                a: &[$type_id],
                b: &[$type_id],
            ) -> Result<$type_id, &'static str> {
                same_dimension(a, b)?;

                #[cfg(feature = $simd_size)]
                {
                    let size = a.len() - (a.len() % $size);
                    let c = a
                        .chunks_exact($size)
                        .map($simd_type::from_slice_unaligned)
                        .zip(b.chunks_exact($size).map($simd_type::from_slice_unaligned))
                        .map(|(a, b)| {
                            let c = (a - b);
                            c * c
                        })
                        .sum::<$simd_type>()
                        .sum();

                    let d: $type_id = a[size..]
                        .iter()
                        .zip(&b[size..])
                        .map(|(p, q)| (p - q).powi(2))
                        .sum();
                    Ok((d + c))
                }
                #[cfg(not(feature = $simd_size))]
                {
                    #[cfg(all(
                        not(feature = "no_std"),
                        any(target_arch = "x86", target_arch = "x86_64")
                    ))]
                    {
                        if a.len() >= $avx2_min
                            && std::is_x86_feature_detected!("avx2")
                            && std::is_x86_feature_detected!("fma")
                        {
                            return Ok(unsafe { x86_avx2::$avx2_euclid(a, b) });
                        }
                    }

                    Ok($port_euclid(a, b))
                }
            }
        }
    };
}

simd_optimized_impl!(
    f32,
    f32x16,
    16,
    "simd",
    8,
    dot_f32,
    manhattan_f32,
    euclidean_f32,
    dot_f32_portable,
    manhattan_f32_portable,
    euclidean_f32_portable
);
simd_optimized_impl!(
    f64,
    f64x8,
    8,
    "simd",
    4,
    dot_f64,
    manhattan_f64,
    euclidean_f64,
    dot_f64_portable,
    manhattan_f64_portable,
    euclidean_f64_portable
);

#[cfg(test)]
mod tests {
    use super::*;

    fn make_pair_f32(n: usize) -> (Vec<f32>, Vec<f32>) {
        let a: Vec<f32> = (0..n)
            .map(|i| (((i * 37 + 11) % 97) as f32 - 48.0) * 0.25)
            .collect();
        let b: Vec<f32> = (0..n)
            .map(|i| (((i * 53 + 7) % 89) as f32 - 44.0) * 0.25)
            .collect();
        (a, b)
    }

    fn make_pair_f64(n: usize) -> (Vec<f64>, Vec<f64>) {
        let a: Vec<f64> = (0..n)
            .map(|i| (((i * 37 + 11) % 97) as f64 - 48.0) * 0.25)
            .collect();
        let b: Vec<f64> = (0..n)
            .map(|i| (((i * 53 + 7) % 89) as f64 - 44.0) * 0.25)
            .collect();
        (a, b)
    }

    #[test]
    fn test_simd_metrics_f32_all_lengths() {
        let mut dims: Vec<usize> = (0..=100).collect();
        dims.extend_from_slice(&[127, 128, 129, 255, 256, 784]);
        for n in dims {
            let (a, b) = make_pair_f32(n);
            let ref_dot: f64 = -a
                .iter()
                .zip(&b)
                .map(|(&x, &y)| (x as f64) * (y as f64))
                .sum::<f64>();
            let ref_man: f64 = a
                .iter()
                .zip(&b)
                .map(|(&x, &y)| (x as f64 - y as f64).abs())
                .sum::<f64>();
            let ref_euc: f64 = a
                .iter()
                .zip(&b)
                .map(|(&x, &y)| {
                    let d = x as f64 - y as f64;
                    d * d
                })
                .sum::<f64>();

            let got_dot = f32::dot_product(&a, &b).unwrap() as f64;
            let got_man = f32::manhattan_distance(&a, &b).unwrap() as f64;
            let got_euc = f32::euclidean_distance(&a, &b).unwrap() as f64;

            let tol_dot = 1e-4 * ref_dot.abs().max(1.0);
            let tol_man = 1e-4 * ref_man.abs().max(1.0);
            let tol_euc = 1e-4 * ref_euc.abs().max(1.0);
            assert!(
                (got_dot - ref_dot).abs() <= tol_dot,
                "f32 dot n={}: got={} ref={}",
                n,
                got_dot,
                ref_dot
            );
            assert!(
                (got_man - ref_man).abs() <= tol_man,
                "f32 manhattan n={}: got={} ref={}",
                n,
                got_man,
                ref_man
            );
            assert!(
                (got_euc - ref_euc).abs() <= tol_euc,
                "f32 euclidean n={}: got={} ref={}",
                n,
                got_euc,
                ref_euc
            );

            #[cfg(not(feature = "simd"))]
            {
                assert!((dot_f32_portable(&a, &b) as f64 - ref_dot).abs() <= tol_dot);
                assert!((manhattan_f32_portable(&a, &b) as f64 - ref_man).abs() <= tol_man);
                assert!((euclidean_f32_portable(&a, &b) as f64 - ref_euc).abs() <= tol_euc);
            }
        }
    }

    #[test]
    fn test_simd_metrics_f64_all_lengths() {
        let mut dims: Vec<usize> = (0..=100).collect();
        dims.extend_from_slice(&[127, 128, 129, 255, 256, 784]);
        for n in dims {
            let (a, b) = make_pair_f64(n);
            let ref_dot: f64 = -a.iter().zip(&b).map(|(&x, &y)| x * y).sum::<f64>();
            let ref_man: f64 = a.iter().zip(&b).map(|(&x, &y)| (x - y).abs()).sum::<f64>();
            let ref_euc: f64 = a
                .iter()
                .zip(&b)
                .map(|(&x, &y)| {
                    let d = x - y;
                    d * d
                })
                .sum::<f64>();

            let got_dot = f64::dot_product(&a, &b).unwrap();
            let got_man = f64::manhattan_distance(&a, &b).unwrap();
            let got_euc = f64::euclidean_distance(&a, &b).unwrap();

            let tol_dot = 1e-11 * ref_dot.abs().max(1.0);
            let tol_man = 1e-11 * ref_man.abs().max(1.0);
            let tol_euc = 1e-11 * ref_euc.abs().max(1.0);
            assert!(
                (got_dot - ref_dot).abs() <= tol_dot,
                "f64 dot n={}: got={} ref={}",
                n,
                got_dot,
                ref_dot
            );
            assert!(
                (got_man - ref_man).abs() <= tol_man,
                "f64 manhattan n={}: got={} ref={}",
                n,
                got_man,
                ref_man
            );
            assert!(
                (got_euc - ref_euc).abs() <= tol_euc,
                "f64 euclidean n={}: got={} ref={}",
                n,
                got_euc,
                ref_euc
            );

            #[cfg(not(feature = "simd"))]
            {
                assert!((dot_f64_portable(&a, &b) - ref_dot).abs() <= tol_dot);
                assert!((manhattan_f64_portable(&a, &b) - ref_man).abs() <= tol_man);
                assert!((euclidean_f64_portable(&a, &b) - ref_euc).abs() <= tol_euc);
            }
        }
    }

    #[test]
    fn test_simd_metrics_dimension_mismatch_and_signs() {
        assert!(f32::euclidean_distance(&[1.0, 2.0], &[1.0]).is_err());
        assert!(f64::euclidean_distance(&[1.0, 2.0], &[1.0]).is_err());

        // Exact integer values across all 4 accumulators + epilogue + tail (n = 45)
        let a32 = vec![-2.0f32; 45];
        let b32 = vec![3.0f32; 45];
        assert_eq!(f32::dot_product(&a32, &b32).unwrap(), 270.0f32);
        assert_eq!(f32::manhattan_distance(&a32, &b32).unwrap(), 225.0f32);
        assert_eq!(f32::euclidean_distance(&a32, &b32).unwrap(), 1125.0f32);

        let a64 = vec![-2.0f64; 23];
        let b64 = vec![3.0f64; 23];
        assert_eq!(f64::dot_product(&a64, &b64).unwrap(), 138.0f64);
        assert_eq!(f64::manhattan_distance(&a64, &b64).unwrap(), 115.0f64);
        assert_eq!(f64::euclidean_distance(&a64, &b64).unwrap(), 575.0f64);
    }
}
