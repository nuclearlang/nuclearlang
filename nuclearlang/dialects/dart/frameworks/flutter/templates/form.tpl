{{decorators}}class {{name}} {
  const {{class_name}}({{#fields}}{{#@first}}{{{/@first}}{{^optional}}{{^default}}required {{/default}}{{/optional}}this.{{name}}{{#default}} = {{default}}{{/default}}{{^@last}}, {{/@last}}{{#@last}}}{{/@last}}{{/fields}});

{{#fields}}
  final {{type}}{{#optional}}?{{/optional}} {{name}};
{{/fields}}

  /// The rules of each field, in the order they are checked.
  static final Map<String, List<Rule>> rules = {
{{#fields}}
    '{{name}}': [
{{#decor.required}}
      Rules.required({{decor.required.args}}),
{{/decor.required}}
{{#tinfo.is.int}}
      Rules.number(),
{{/tinfo.is.int}}
{{#tinfo.is.double}}
      Rules.number(),
{{/tinfo.is.double}}
{{#tinfo.is.bigint}}
      Rules.bigint(),
{{/tinfo.is.bigint}}
{{#tinfo.is.bigdouble}}
      Rules.bigdouble(),
{{/tinfo.is.bigdouble}}
{{#tinfo.is.DateTime}}
      Rules.dateTime(),
{{/tinfo.is.DateTime}}
{{#decor.email}}
      Rules.email({{decor.email.args}}),
{{/decor.email}}
{{#decor.url}}
      Rules.url({{decor.url.args}}),
{{/decor.url}}
{{#decor.minLength}}
      Rules.minLength({{decor.minLength.args}}),
{{/decor.minLength}}
{{#decor.maxLength}}
      Rules.maxLength({{decor.maxLength.args}}),
{{/decor.maxLength}}
{{#decor.min}}
{{#tinfo.is.bigint}}
      Rules.minExact({{decor.min.args}}),
{{/tinfo.is.bigint}}
{{#tinfo.is.bigdouble}}
      Rules.minExact({{decor.min.args}}),
{{/tinfo.is.bigdouble}}
{{^tinfo.is.bigint}}
{{^tinfo.is.bigdouble}}
      Rules.min({{decor.min.args}}),
{{/tinfo.is.bigdouble}}
{{/tinfo.is.bigint}}
{{/decor.min}}
{{#decor.max}}
{{#tinfo.is.bigint}}
      Rules.maxExact({{decor.max.args}}),
{{/tinfo.is.bigint}}
{{#tinfo.is.bigdouble}}
      Rules.maxExact({{decor.max.args}}),
{{/tinfo.is.bigdouble}}
{{^tinfo.is.bigint}}
{{^tinfo.is.bigdouble}}
      Rules.max({{decor.max.args}}),
{{/tinfo.is.bigdouble}}
{{/tinfo.is.bigint}}
{{/decor.max}}
{{#decor.pattern}}
      Rules.pattern({{decor.pattern.args}}),
{{/decor.pattern}}
{{#decor.matches}}
      Rules.matches({{decor.matches.args}}),
{{/decor.matches}}
    ],
{{/fields}}
  };

  /// The values of a new form.
  static const Map<String, Object?> initial = {
{{#fields}}
    '{{name}}': {{#default}}{{default}}{{/default}}{{^default}}{{#tinfo.is.string}}''{{/tinfo.is.string}}
{{#tinfo.is.boolean}}false{{/tinfo.is.boolean}}{{^tinfo.is.string}}{{^tinfo.is.boolean}}null{{/tinfo.is.boolean}}{{/tinfo.is.string}}{{/default}},
{{/fields}}
  };

  static {{class_name}} fromValues(Map<String, Object?> v) => {{class_name}}(
{{#fields}}
        {{name}}: {{#tinfo.is.int}}Rules.asInt(v['{{name}}']){{^optional}}!{{/optional}}{{/tinfo.is.int}}
{{#tinfo.is.double}}Rules.asDouble(v['{{name}}']){{^optional}}!{{/optional}}{{/tinfo.is.double}}{{#tinfo.is.bigint}}Rules.asBigInt(v['{{name}}']){{^optional}}!{{/optional}}{{/tinfo.is.bigint}}{{#tinfo.is.bigdouble}}Rules.asBigDouble(v['{{name}}']){{^optional}}!{{/optional}}{{/tinfo.is.bigdouble}}{{#tinfo.is.DateTime}}Rules.asDateTime(v['{{name}}']){{^optional}}!{{/optional}}{{/tinfo.is.DateTime}}
{{#tinfo.is.boolean}}v['{{name}}'] == true{{/tinfo.is.boolean}}{{^tinfo.is.int}}{{^tinfo.is.double}}{{^tinfo.is.boolean}}{{^tinfo.is.bigint}}{{^tinfo.is.bigdouble}}{{^tinfo.is.DateTime}}{{#tinfo.is.string}}{{#optional}}Rules.asText(v['{{name}}']){{/optional}}{{^optional}}v['{{name}}'] as String{{/optional}}{{/tinfo.is.string}}{{^tinfo.is.string}}v['{{name}}'] as {{type}}{{#optional}}?{{/optional}}{{/tinfo.is.string}}{{/tinfo.is.DateTime}}{{/tinfo.is.bigdouble}}{{/tinfo.is.bigint}}{{/tinfo.is.boolean}}{{/tinfo.is.double}}{{/tinfo.is.int}},
{{/fields}}
      );
{{#methods_code}}

  {{methods_code}}
{{/methods_code}}
}
