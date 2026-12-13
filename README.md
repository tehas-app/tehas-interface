# tehas-interface

The Interface: the UI layer of the tehas system, one of its four core
packages, beside the Factory (tehas-factory), the Industry
(tehas-industry) and tehas-infra.

It holds the pages people use: their models, their rendering, the front-end
files, the A2UI reader and the kit. It holds no server of its own and no
store. The Industry pins it by tag and serves it from its own web server;
every route, setting and API stays the Industry's.

Nothing is built yet. The first target is v2.2.0, released with the 2.2
set of tehas-factory and tehas-industry, through alphas, betas and release
candidates to the final. See [the plan](docs/plans/2026-12-13-interface.md).

Apache-2.0, see `LICENSE` and `NOTICE`. Private for now.
