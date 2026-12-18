{{decorators}}class {{name}}({{#extends}}{{extends}}{{/extends}}{{^extends}}Mcp{{/extends}}):
    {{#doc}}{{doc}}

    {{/doc}}{{#params_list}}{{#decor.mount}}_mount_{{name}} = {{#decor.mount.arg}}{{decor.mount.arg}}{{/decor.mount.arg}}{{^decor.mount.arg}}None{{/decor.mount.arg}}
    {{/decor.mount}}{{/params_list}}{{#body}}{{body}}{{/body}}
