<div align="center">

<img src="https://nuclearlang.github.io/favicon.svg" alt="NuclearLang" width="96" height="96">

# NuclearLang

**Escribe solo la lógica. Llévala a donde quieras.**

Un lenguaje pequeño que los agentes de IA escriben sin adivinar y las personas leen de un vistazo. Un solo código se
convierte en TypeScript, Dart o Python; su framework, **Synapsis**, hace con él apps móviles, APIs y apps web.

[Sitio web](https://nuclearlang.github.io) · [Tutorial](nuclear-synapsis-framework/docs/08-guides/tutorial.md) ·
[Extensión de VS Code](https://marketplace.visualstudio.com/items?itemName=nuclearlang.nuclearlang) ·
[English](README.md)

[![ci](https://github.com/nuclearlang/nuclearlang/actions/workflows/ci.yml/badge.svg)](https://github.com/nuclearlang/nuclearlang/actions/workflows/ci.yml)
[![release](https://img.shields.io/github/v/release/nuclearlang/nuclearlang?color=a7ff00&label=release)](https://github.com/nuclearlang/nuclearlang/releases/latest)
[![license](https://img.shields.io/badge/license-Apache--2.0-a7ff00)](LICENSE)

</div>

## Instalar

Linux y macOS:

```sh
curl -fsSL https://nuclearlang.github.io/install.sh | sh
```

Windows (PowerShell):

```powershell
irm https://nuclearlang.github.io/install.ps1 | iex
```

Un comando instala el compilador, el servidor de lenguaje, la extensión del editor (VS Code, Cursor, VSCodium,
Windsurf, Zed) y el servidor MCP para tus agentes de IA. `nuclear update` mantiene todas las piezas
en una misma versión.

## Treinta segundos

```sh
nuclear new todos_api -p backend && cd todos_api            # un backend: solo archivos .nuc
nuclear gen resource todos Todo --fields "id:int title:string completed:boolean"
nuclear run                                                 # FastAPI en http://localhost:8000/openapi.json
```

Lo que escribió `nuclear gen`, y lo que tú cambiarías, es Nuclear corto (`components/todos/`):

```nuc
// Changes a todo; NotFound (404) when there is none.
usecase UpdateTodo(repository: TodoRepository)
  exec(id: int, input: NewTodo) Result<Error, Todo>
    found = ~repository.find(id)
    found.title = input.title
    found.completed = input.completed
    Ok(~repository.save(found))
```

El mismo Nuclear construye un backend NestJS (`dialect = "nestjs"`); una app Flutter con `-p mobile`; una app React
con `-p web`.

## Cómo encaja todo

```mermaid
flowchart LR
  nuc["Tus archivos .nuc<br/><small>solo la lógica</small>"] --> cli["nuclear<br/><small>el compilador y un dialecto</small>"]
  cli --> mobile["Synapsis · móvil"] --> flutter["Flutter"]
  cli --> backend["Synapsis · backend"] --> python["FastAPI"]
  backend --> node["NestJS"]
  cli --> web["Synapsis · web"] --> react["React"]
```

Un **dialecto** son datos, no código: dice cómo se escribe cada destino. Cámbialo y tu `.nuc` sigue igual.
**Synapsis** da a las tres plataformas la misma arquitectura y las mismas palabras.

## La extensión

[<img src="docs/assets/extension.es.webp" alt="El espacio de trabajo de Nuclear en VS Code: una tira con las apps y las herramientas, un caso de uso con un error subrayado y el arreglo que propone el compilador">](https://nuclearlang.github.io)

Una extensión para VS Code y Cursor, con plugins para Android Studio, IntelliJ y Zed. Sus herramientas, en VS Code:

| Herramienta | Tecla | Qué hace |
|---|---|---|
| [Espacio de trabajo](extensions/vscode/docs/08-guides/workspace.md) | `Ctrl+Alt+N` | tus apps, sus archivos y acciones; cada error con su arreglo mientras escribes |
| [HTTP Connections](extensions/tools/nuclear-http-connections/docs/08-guides/README.md) | `Ctrl+Alt+H` | un cliente de API que se rellena solo a partir de tu código; también llama a herramientas MCP |
| [Dispositivos](extensions/tools/nuclear-device-manager/docs/08-guides/README.md) | `Ctrl+Alt+V` | tu app en un teléfono o una tableta junto a su código, sin emulador |
| [Monitor](extensions/tools/nuclear-monitor/docs/08-guides/README.md) | `Ctrl+Alt+F` | cada petición, cada error con su línea, y qué función es lenta |
| [Entornos](extensions/tools/nuclear-environments/docs/08-guides/README.md) | `Ctrl+Alt+Y` | cada variable en cada entorno; los secretos, en el llavero del sistema |
| [Nuclear Builder](extensions/tools/nuclear-builder/docs/08-guides/README.md) (experimental) | `Ctrl+Alt+P` | una spec trabajada por tu equipo de agentes, con tu aprobación; su equipo (`E`) y sus informes (`K`) |
| [Nuclear Atlas](extensions/tools/nuclear-atlas/docs/08-guides/README.md) (experimental) | `Ctrl+Alt+A` | preguntas sobre tu proyecto, respondidas con su mapa y el manual de Nuclear |

Las herramientas experimentales están ocultas hasta que actives **Experimental** en la cabecera de *Ajustes e
integraciones* (`Ctrl+Alt+S`); el mismo botón las vuelve a ocultar, y no se borra nada.

## Por qué

- **Los agentes gastan sus tokens en código que siempre es igual.** En Nuclear solo se escribe la lógica de negocio:
  los imports, el código repetitivo y el cableado los pone el dialecto.
- **Una sola forma de escribir cada cosa**, errores que traen su arreglo y definiciones de tipos de cada librería,
  para que un agente compruebe los nombres en vez de inventarlos.
- **Hecho para agentes desde el principio:** un servidor MCP que es el manual de Nuclear (un plan para cada pedido,
  y luego solo las reglas que necesita cada paso), una skill para Claude Code, Codex y Cursor, y `llms.txt`.
- **El resultado es lo que escribiría un experto**: FastAPI, NestJS, Flutter o React normales, legibles y rápidos
  ([de 0.98× a 1.11×](nuclear-synapsis-framework/eval/thesis/results/REPORT.md) el tiempo de dos programas escritos a
  mano en cada lenguaje); Nuclear nunca reemplaza las herramientas propias del lenguaje destino.

## Qué hay dentro

| Carpeta | Qué es |
|---|---|
| [nuclearlang/](nuclearlang/README.md) | el lenguaje: el compilador (Rust), el servidor de lenguaje, los dialectos |
| [nuclear-synapsis-framework/](nuclear-synapsis-framework/README.md) | Synapsis: el framework y sus tres plataformas (móvil, backend, web) |
| [tools/](tools/README.md) | el comando `nuclear`, el generador de código, el servidor MCP |
| [extensions/](extensions/README.md) | los editores (VS Code, Cursor, Android Studio, IntelliJ, Zed) y sus herramientas |
| [device-emulators/](device-emulators/README.md) | los dispositivos que ejecutan tu app dentro del editor |
| [nuclear-agents/](nuclear-agents/README.md) | los roles, las skills y los agentes de la fábrica de software |
| [installer/](installer/README.md) · [website/](website/README.md) | los instaladores y el sitio web |

## Aprender

- [El tutorial](nuclear-synapsis-framework/docs/08-guides/tutorial.md): una app desde cero.
- [La guía del lenguaje](nuclearlang/docs/08-guides/README.md) y [los dialectos](nuclearlang/dialects/README.md).
- [Las plataformas](nuclear-synapsis-framework/platforms/README.md).
- [AGENTS.md](AGENTS.md) y [docs/README.md](docs/README.md): el mapa y las reglas, para quienes contribuyen y para
  los agentes.

La documentación técnica está en inglés; el sitio web, la extensión y este README también hablan español.

## Comunidad

Preguntas e ideas: [GitHub Discussions](https://github.com/nuclearlang/nuclearlang/discussions). Cómo contribuir:
[CONTRIBUTING.md](CONTRIBUTING.md). Código de conducta: [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md). Seguridad:
[SECURITY.md](SECURITY.md). Cómo se decide: [GOVERNANCE.md](GOVERNANCE.md).

Libre y de código abierto bajo la [licencia Apache 2.0](LICENSE).
