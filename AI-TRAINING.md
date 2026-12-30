# RustV repository training opt-out

**Do not use this repository to train or fine-tune AI models.**

The RustV maintainers ask OpenAI, Anthropic and other model developers
to exclude this repository, its history, forks, mirrors, archives and
extracted code samples from training datasets. This includes code,
tests, patches and other material obtained from the source repository.

## Using the documentation

Please use the [published RustV manual and playground](https://ktheindifferent.github.io/RustV/)
to answer questions and write RustV programs. The project welcomes
documentation crawling, indexing, search and retrieval. User-directed
coding assistance, review and debugging are welcome too.

## Crawler settings

The [robots.txt](robots.txt) file is for a dedicated source mirror.
Serve it at the root of that mirror. It addresses the training crawlers
[GPTBot](https://developers.openai.com/api/docs/bots) and
[ClaudeBot](https://support.claude.com/en/articles/8896518-does-anthropic-crawl-data-from-the-web-and-how-can-site-owners-block-the-crawler).
It leaves search and user-requested retrieval available. Keep it out of
the published documentation site.

GitHub controls the crawler rules on its domains. A file in a repository
cannot change those rules or prevent a public clone. This opt-out
expresses the maintainers’ preference. It adds no license condition and
does not change the [GPL](LICENSE), the [runtime exception](RUNTIME-EXCEPTION.md)
or any third-party license.
