---
id: dialects/fastapi
title: "fastapi: the backend in Python"
budget: 1200
---
# fastapi

The same Nuclear as any backend; only underneath changes. `build/` is a Python package: `app/`, `tests/`,
`pyproject.toml`. The app serves on `127.0.0.1:8000` (`HOST`, `PORT`); tests run with pytest; an `mcp` over stdio:
`python -m synapsis.mcp [<Name>]` from `build/`. Libraries underneath: FastAPI, pydantic, SQLAlchemy 2 async, LangChain,
LangGraph, Chroma. A target class: `defs_search {text, dialect: "fastapi"}`. Python comes with NuclearLang.
