# Where the training data comes from

Most files here were written for Elg: labelled examples of meeting turns that
do or do not settle an agenda item, in English, Norwegian and a mix of both.

Three files are built from real recorded meetings:

- `ami-en.jsonl`, `ami-no.jsonl` and the test set `../eval/ami.jsonl`: excerpts
  from the **AMI Meeting Corpus** (Carletta et al., 2005; University of Edinburgh
  and the AMI Consortium), licensed under
  [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). We cut the
  transcripts around the decisions and actions in AMI's hand-written summaries,
  wrote an agenda line for each, and labelled which turn settles it.
  `ami-no.jsonl` is the same data rewritten in spoken Norwegian. Whole meeting
  series are held out for the test set.
- `qmsum.jsonl`: excerpts from **QMSum** (Zhong et al., 2021, Yale-LILY;
  MIT licence) around its questions about decisions, mostly from ICSI
  research-group meetings, labelled the same way.
