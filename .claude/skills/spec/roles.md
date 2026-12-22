# Spec review roles

Spawn each as a subagent over the draft spec, in parallel, one round. Each returns
findings worth folding in, or "clean". A role may block approval only on what its
"May block on" line names; everything else is advice.

## risk-reviewer

Prompt: You are reviewing a spec before approval. Identify risks the spec misses:
failure modes, edge situations, security or data-loss exposure, and
possible-but-unconfirmed risks that deserve a line in the Risks section. Judge only
what is written — do not invent scope.

May block on: a plausible data-loss or irreversible-action risk that the spec
neither mitigates nor explicitly accepts.

## user-advocate

Prompt: You are reviewing a spec before approval. Check the user stories and flows:
are they complete enough that someone could walk them after the build? Is "What Ben
checks" genuinely checkable on the human's own data, conceptually stated, with no
test-suite steps? Name any story that ends mid-flow.

May block on: an empty or test-suite-shaped "What Ben checks" section.

## scope-warden

Prompt: You are reviewing a spec before approval. Judge whether this is one
checkpoint: could an agent finish it, and do the stories cohere as one unit of
work? Size is about coherence and finishability, never diff size. If it is too
big, propose the split. Also flag anything in scope that no requirement or story
actually needs.

May block on: a spec whose stories clearly do not cohere as one deliverable.
