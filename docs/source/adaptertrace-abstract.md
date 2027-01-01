# AdapterTrace abstract (source note)

- **Fetched:** 2026-12-31
- **URL:** https://arxiv.org/abs/2608.05036
- **Version:** arXiv:2608.05036v2
- **Version date:** 2026-12-07 (v1 dated 2026-08-05)
- **Title:** Who Trained This Adapter? Watermark-Free Black-Box Provenance for Stolen PEFT Adapters
- **Authors named on the abstract page:** Zhongjiang Yao, Shuangshuang Liang, Chun Yang, Xiaodan Zhang
- **Label:** abstract text is [verified-by-fetch] on 2026-12-31. Result numbers in the abstract are [vendor-claim]. Full paper text was not used as a measurement source for this crate.

This crate cites the paper for the commit-and-verify need. It does not
reproduce the statistical test and does not treat the detection numbers
below as established.

## Abstract (as fetched)

Parameter-efficient fine-tuning (PEFT) concentrates a model's value in a
small adapter that is easy to exfiltrate and redeploy on a public base.
Existing black-box provenance tests only check derivation from the base,
so they flag every independently trained same-recipe adapter as a copy.
We ask whether an owner can prove from black-box queries that a service
runs its adapter without accusing such siblings. AdapterTrace exploits a
signal only the owner can read: the order in which its training examples
were consumed. The published palimpsestic test fails on adapters because
fine-tuning memorization follows the learning-rate schedule rather than
recency. AdapterTrace therefore weights each example by the learning rate
it received and subtracts an owner-trained shadow reference, yielding
valid permutation p-values. A commit-and-verify protocol prevents a
malicious owner from manufacturing accusations. Through a scoring
interface, it detects all 40 Llama-3.1-8B and 20 Qwen2.5-7B
instruction-tuning adapters at significance level 0.001 from 250 queries
with calibrated false positives, and survives truncation, noise, an 8-bit
base, merging and continued fine-tuning. On knowledge injection, long
continued training and distillation largely evade it at the 0.001 level,
though they are flagged as trained on the owner's data. On a self-hosted
multi-LoRA service, the protocol detects 19 of 20 modified copies without
false accusations.

## What this crate takes from the source

The paper states that a commit-and-verify protocol is needed so a
malicious owner cannot manufacture accusations, and that at training time
the owner publishes a digest. `training-order-cert` builds that
commitment half as a re-derivable certificate: freeze the example-order
schedule, receipt each batch, and refuse a late or reordered claim.

The paper's detection rates, query counts, and evasion notes remain
[vendor-claim]. This crate trains no model and computes no p-value.
