---
id: mobile/forms
title: forms (mobile): form model, formmanager, SynapsisForm
kinds: [form, formmanager]
budget: 2900
---
# Forms

A form model in `presentation/<screen>/forms/` (no word) with rules on its fields; a `@form(F) formmanager` in
`managers/`; `SynapsisForm` in the view.

```nuclear
// What the sign-up form asks.
SignUpForm
  @required
  @email
  email: string
  @minLength(8)
  password: string
  @matches("password")
  repeat: string

@form(SignUpForm)
formmanager SignUpManager
  (session: SessionComponent)

  // the email must be free: the message, or null when it passes
  @validate("email")
  emailFree(value: string) string?
    match ~session.emailFree(value)
      Ok(free) -> free ? null : "session.signUp.taken"
      Err(e) -> e.message
```

- Rules: `@required @email @url @minLength(n) @maxLength(n) @min(n) @max(n) @pattern(r"...") @matches("field")`.
- A field's type is checked and read from its text with no rule written: `int`, `double`, `bigint`, `bigdouble`,
  `DateTime` (typed as `2026-01-15 09:30`). A `boolean` is a `FormCheckbox`; `@required` on it means "must be checked".
  Their messages come translated (English, Spanish): write no key for them; `message = "key"` only for a text of
  your own. `@validate("field")` on a manager method: a remote check, 400 ms after the
  last key; it returns the message or `null`. Business rules stay in the use case. An optional field (`phone?:
  string`) left empty passes its rules and reaches the model as `null`, never `""`.
- The form manager goes in the screen's `providers`; the statemanager receives the form model on submit. To edit
  a row: `UserFormManager.reset()`, then `UserFormManager.change("name", user.name)` for each field.
- In a dialog: its content is a method of the screen (`formDialog(context: BuildContext) Widget`), shown with
  `Popups.show(context, formDialog(context))`; only the screen reaches its managers (a separate widget: N0227).
- View: `SynapsisForm(manager = SignUpManager, onSubmit = (form) => AccountManager.signUp(form), child =
  Column(children = [FormTextField("email", label = "Email"), FormSubmit(child = Text("Send"))]))`; also
  `FormCheckbox`, `FormInput<T>("field", builder = ...)`.
- Tests: `form = inject<SignUpManager>()`, `form.change("email", "x")`, `~form.submit((f) => null)`,
  `form.state.errorOf("email")`; in a view, `~tester.enterTextIn("Email", "x")` fills the field by its label.
