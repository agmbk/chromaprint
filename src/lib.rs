use rusty_chromaprint::{Configuration, Fingerprinter, MatchError, match_fingerprints};

#[derive(Debug)]
pub(crate) struct ChromaPrint {
    /// The length of the best segment in seconds.
    pub best_length: f32,
    /// Similarity score (0-1, higher = more similar)
    pub score: f32,
    /// Coverage percentage (0-1, higher = more coverage)
    pub coverage: f32,
    /// The offset in seconds between the first and second buffer.
    pub offset: f32,
}

impl ChromaPrint {
    /// Computes audio fingerprint similarity using ChromaPrint.
    ///
    /// # Arguments
    ///
    /// - `s1`, `s2`: Audio samples to compare
    /// - `sample_rate`: Input sample rate (Hz)
    /// - `channels`: Number of audio channels
    pub fn compute(
        s1: &[f32],
        s2: &[f32],
        sample_rate1: u32,
        sample_rate2: u32,
        channels: u32,
    ) -> Result<Option<ChromaPrint>, MatchError> {
        /// Maximum chromaprint score
        const MAX_SCORE: f32 = 32.0;

        let config = Configuration::preset_test1();

        let mut printer1 = Fingerprinter::new(&config);
        let mut printer2 = Fingerprinter::new(&config);

        Self::feed_printer(&mut printer1, s1, sample_rate1, channels);
        Self::feed_printer(&mut printer2, s2, sample_rate2, channels);

        let fingerprint1 = printer1.fingerprint();
        let fingerprint2 = printer2.fingerprint();

        let segments = match_fingerprints(fingerprint1, fingerprint2, &config)?;
        let Some(mut best_segment) = segments.first() else {
            return Ok(None);
        };

        let total_duration_seconds =
            (s1.len() as f32 / sample_rate1 as f32).min(s2.len() as f32 / sample_rate2 as f32);

        let mut weighted_score_sum: f32 = 0.0;
        let mut match_duration_seconds: f32 = 0.0;

        for s in &segments {
            if best_segment.items_count > s.items_count {
                best_segment = s;
            }

            let duration = s.end1(&config) - s.start1(&config);
            // Normalize score to 0-1 range and invert it
            let normalized_score = (1.0 - (s.score as f32 / MAX_SCORE)).max(0.0);

            weighted_score_sum += normalized_score * duration;
            match_duration_seconds += duration;
        }

        let score = if match_duration_seconds > 0.0 {
            (weighted_score_sum / match_duration_seconds).min(1.0)
        } else {
            0.0
        };

        let coverage = if total_duration_seconds > 0.0 {
            (match_duration_seconds / total_duration_seconds).min(1.0)
        } else {
            0.0
        };

        Ok(Some(Self {
            best_length: best_segment.end1(&config) - best_segment.start1(&config),
            score,
            coverage,
            offset: best_segment.start1(&config) - best_segment.start2(&config),
        }))
    }

    /// Feeds f32 samples to the printer in chunks
    fn feed_printer(printer: &mut Fingerprinter, samples: &[f32], rate: u32, channels: u32) {
        const BUFFER_SIZE: usize = 2048;

        printer
            .start(rate, channels)
            .expect("Audio config must be valid");

        let mut chunk_buffer = [0i16; BUFFER_SIZE];
        for chunk in samples.chunks(BUFFER_SIZE) {
            for (src, dst) in chunk.iter().zip(chunk_buffer.iter_mut()) {
                *dst = (src.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
            }

            printer.consume(&chunk_buffer[..chunk.len()]);
        }

        printer.finish();
    }
}
