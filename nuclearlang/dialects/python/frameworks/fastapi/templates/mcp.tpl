{{decorators}}class {{name}}(Mcp):
    {{#doc}}{{doc}}

    {{/doc}}{{#params_list}}{{#decor.mount}}_mount_{{name}} = {{#decor.mount.arg}}{{decor.mount.arg}}{{/decor.mount.arg}}{{^decor.mount.arg}}None{{/decor.mount.arg}}
    {{/decor.mount}}{{/params_list}}{{#body}}{{body}}{{/body}}
