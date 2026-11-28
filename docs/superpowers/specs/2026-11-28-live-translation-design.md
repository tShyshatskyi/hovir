# Live translation while someone speaks – design

## Why

When someone talks without stopping, captions in the other language appear only after the sentence ends: up to
15–20 s of nothing, then a wall of text. Long sentences in big text also don't fit the captions window. People
can't follow the call.

## What changes

1. **Grey live translation.** While a sentence is being spoken in the other language, the captions show the
   translation of everything said so far in that sentence, in grey. It is re-translated as more words come, so
   any grey word can change. Decided by Taras: the whole unfinished sentence is grey and may change, not only
   the end of it.
2. **White when finished.** When the sentence ends, its final translation replaces the grey text in white and
   never changes. The transcript keeps only finished sentences, as now.
3. **Newest text always visible.** Captions stick to the bottom of the window; when the text doesn't fit, older
   lines move up and out of view instead of the newest words being cut off.
4. **Dragging the captions window** must not make the captions disappear (a separate bug, fixed alongside).

## How (builder's calls, checked with a test against Google on 4 long run-on sentences)

- Send the sentence so far to Google when it has grown by about 3 words or 1.5 s has passed, whichever comes
  first; never more than one request in flight per speaker (a newer text replaces a waiting one). About one
  request per 1.5 s per speaker: modest for the free endpoint.
- Finished sentences go first; a live request never delays a final one.
- Speech already in the user's language: its live words are shown grey too, white when finished (consistent).
- Until the final translation of a finished sentence arrives, its last grey translation stays (not "…").
- Offline mode (or after online failures): no live translation (the offline translator is weak on half
  sentences); whole sentences as today.
- The grey colour must still read well on the transparent window (same outline as the white text).

## Not changing

Speech recognition, the transcript, settings, translation of finished sentences.

## Approaches considered

- Each chunk translated alone: stable but loses context; rejected.
- Add only the new tail of each re-translation: tested, Google rewrites the start, tracking is lost after 2
  chunks; rejected.
- Show only words two re-translations agree on, grey guess after them: works, but more complex, and Taras prefers
  the whole unfinished sentence grey and changeable.
- **Chosen:** re-translate the whole unfinished sentence, grey until it ends.
