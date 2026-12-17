{{#decor.tool}}@Mcp.tool({{#decor.tool.args}}{{decor.tool.args}}{{/decor.tool.args}})
{{/decor.tool}}{{#decor.resource}}@Mcp.resource({{decor.resource.args}})
{{/decor.resource}}{{#decor.prompt}}@Mcp.prompt({{#decor.prompt.args}}{{decor.prompt.args}}{{/decor.prompt.args}})
{{/decor.prompt}}{{#decor.middleware}}@Mcp.middleware
{{/decor.middleware}}{{decorators}}{{public_names}}{{#async}}async {{/async}}def {{name}}{{generics}}(self{{#params}}, {{params}}{{/params}}){{#ret}} -> {{ret}}{{/ret}}:
    {{#doc}}{{doc}}
    {{/doc}}{{body}}
