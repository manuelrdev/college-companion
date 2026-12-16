# Learning science in College Companion

College Companion follows the Learning Harness idea: a fixed loop of **Measure → Plan → Teach → Practice**, with every phase grounded in techniques that have strong experimental support. This page lists the research, what the app does with it, and where the code lives.

## The techniques

| Technique                           | Key evidence                                                           | What the app does                                                                                                   |
| ----------------------------------- | ---------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------- |
| Retrieval practice (testing effect) | Roediger & Karpicke, 2006; rated high utility by Dunlosky et al., 2013 | Measure opens with retrieval questions; the Review Queue asks you to recall before showing the answer               |
| Pre-testing                         | Kornell, Hays & Bjork, 2009                                            | Measure asks questions _before_ teaching, even if you get them wrong; errors make the later explanation stick       |
| Distributed practice (spacing)      | Dunlosky et al., 2013 (high utility); FSRS                             | Plan schedules reviews at about 1, 3, 7, and 14 days; the Review Queue spaces each idea with FSRS                   |
| Interleaved practice                | Rohrer & Taylor, 2007                                                  | Plan mixes chapters; Practice and the drill chip mix current and older topics; the Review Queue alternates chapters |
| Self-explanation                    | Chi et al., 1994                                                       | Teach ends with a why/how question you answer in your own words; the Feynman chip makes this the whole turn         |
| Elaborative interrogation           | Dunlosky et al., 2013 (moderate utility)                               | Teach asks _why_ and _how_ before moving on                                                                         |
| Dual coding                         | Paivio; applied in Dunlosky-style reviews                              | Teach pairs words with a worked example and a Mermaid diagram or table                                              |
| Hypercorrection                     | Butterfield & Metcalfe, 2001                                           | Confidence is asked before feedback; high-confidence errors are flagged and reviewed first                          |
| Metacognitive calibration           | Dunlosky & Metcalfe                                                    | The Review Queue shows how often your "Certain" answers were right                                                  |

Techniques Dunlosky et al. rated low utility (rereading, highlighting, summarizing on its own) are not used as study activities.

## Phase rules sent to the model

`phase_guidance` in [src-tauri/src/ai/mod.rs](../src-tauri/src/ai/mod.rs) adds one block to the system prompt for the selected phase:

- **Measure**: a 2–4 question diagnostic pre-test, one question at a time, each with a confidence rating; no answers before attempts; confident errors called out.
- **Plan**: spaced sessions at roughly 1/3/7/14 days, each with a retrieval activity, interleaving chapters, weakest areas first.
- **Teach**: dual coding (worked example plus a diagram or table) and a why/how self-explanation check before new material.
- **Practice**: interleaved transfer problems; the learner attempts first and nothing is revealed until then; confidence with every attempt.

A direct question is still answered in every phase. The routing tiers and billing rules are unchanged: the phase only shapes the tutoring text.

## Study chips

[LearningControls.tsx](../src/features/study/LearningControls.tsx) adds two one-click prompts:

- **Interleaved retrieval drill** (Practice, includes older chapters): mixed questions without chapter labels, confidence before feedback, confident errors first.
- **Feynman self-explanation** (Teach): you explain first in plain words; the tutor probes gaps with why/how questions until the explanation is accurate.

## Review Queue and FSRS

Every saved idea (proposition) becomes a card. The **Review queue** tab in a class:

1. Picks due cards: confident errors first, then the rest, interleaved round-robin across chapters, most-forgotten first within a chapter.
2. Shows the idea's title. You choose a confidence (Guessing, Fairly sure, Certain) and may write an attempt.
3. Reveals the saved idea, then you rate recall: **Again**, **Hard**, **Good**, or **Easy**.
4. Reschedules the card with FSRS-5 at 90% target retention. Again brings it back within the session; other ratings space it out by the new stability.

The scheduler is [src/lib/fsrs.ts](../src/lib/fsrs.ts), using the published FSRS-5 default parameters. Each card stores `stability` (days until recall drops to 90%), `difficulty` (1–10), `due`, `lastReview`, `reps`, `lapses`, `lastRating`, `lastConfidence`, `hypercorrectionFlag`, and the counts used for calibration. A card's chapter is inferred from the materials its citations point to.

Cards are saved by [src-tauri/src/study/review.rs](../src-tauri/src/study/review.rs) at `memory/reviews/<proposition-id>.json` inside the class folder, validated against [the review card schema](../schemas/review-card.schema.json). They travel with the class through sync and portable bundles. If the same card is reviewed on two computers before they sync, the sync engine keeps both versions for conflict review rather than overwriting either.

## AI study help

These features use the Cheap model (see [model routing](model-routing.md#study-assistant-cheap-tier)). They suggest; the learner decides and confirms.

- **Check attempt with AI** (Review queue). After you write an attempt, the Cheap model compares it with the saved idea and its sources and returns feedback, the single most important missing point, and a suggested rating. The suggested **Again / Hard / Good / Easy** button is highlighted after you reveal the answer, but you choose the rating, so your own judgment still trains calibration.
- **Fix in chat** (Review queue). On a confident error, or right after you rate a card **Again**, this opens a new Teach session seeded with the idea, your wrong attempt, and the idea's own cited sources. Repairing a confidently held error immediately is the hypercorrection effect at work.
- **Extracted concepts** (Learning sessions). After a Teach or Measure answer, 2–4 atomic ideas (with their source labels and optional links) are proposed below the answer. **Save selected** stores them with their citations, so they join the Review queue and the Knowledge graph. Ideas that already exist are not proposed again.
- **Confidence pills** (Measure and Practice). Choose **Guessing**, **Fairly sure**, or **Certain** with your answer instead of typing it. The confidence is saved with your message and given to the tutor, so it can call out confident errors.
- **Next-step chip** (beside the phase stepper). When confident errors exist it suggests fixing them first; otherwise, after a couple of answers in a phase, it suggests the next phase (Measure → Teach → Practice) or reviewing weak spots.
- **Auto-link chains with AI** (Knowledge graph). Proposes prerequisite or cause-and-effect chains between your saved ideas. Each proposal is saved only when you choose **Save chain**.
- **Smarter search.** Library search and grounded chat expand your question into a few domain keywords so notes that use different words still match. Offline, search works exactly as before.

## Choosing models for learning

Strong handles Measure, Plan, and Teach; Coding handles programming practice; Vision reads slides and handwriting; Cheap classifies ambiguous questions. See [model routing](model-routing.md#best-model-per-tier-catalog-2026-12-131) for the recommended model in each tier for plan-only and development setups.

## References

- Butterfield, B., & Metcalfe, J. (2001). Errors committed with high confidence are hypercorrected. _Journal of Experimental Psychology: Learning, Memory, and Cognition_, 27(6), 1491–1494.
- Chi, M. T. H., de Leeuw, N., Chiu, M.-H., & LaVancher, C. (1994). Eliciting self-explanations improves understanding. _Cognitive Science_, 18(3), 439–477.
- Dunlosky, J., Rawson, K. A., Marsh, E. J., Nathan, M. J., & Willingham, D. T. (2013). Improving students' learning with effective learning techniques. _Psychological Science in the Public Interest_, 14(1), 4–58.
- Kornell, N., Hays, M. J., & Bjork, R. A. (2009). Unsuccessful retrieval attempts enhance subsequent learning. _Journal of Experimental Psychology: Learning, Memory, and Cognition_, 35(4), 989–998.
- Roediger, H. L., & Karpicke, J. D. (2006). Test-enhanced learning. _Psychological Science_, 17(3), 249–255.
- Rohrer, D., & Taylor, K. (2007). The shuffling of mathematics problems improves learning. _Instructional Science_, 35(6), 481–498.
- Open Spaced Repetition. FSRS-5 algorithm and default parameters. https://github.com/open-spaced-repetition
