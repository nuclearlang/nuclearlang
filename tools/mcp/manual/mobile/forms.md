---
id: mobile/forms
title: forms (mobile): form model, formmanager, SynapsisForm
kinds: [form, formmanager]
budget: 2000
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

- Rules (each takes `message = "key"`): `@required @email @url @minLength(n) @maxLength(n) @min(n) @max(n)
  @pattern(r"...") @matches("field")`. `@validate("field")` on a manager method: a remote check, 400 ms after the
  last key; it returns the message or `null`. Business rules stay in the use case.
- The form manager goes in the screen's `providers`; the statemanager receives the form model on submit.
- View: `SynapsisForm(manager = SignUpManager, onSubmit = (form) => AccountManager.signUp(form), child =
  Column(children = [FormTextField("email", label = "Email"), FormSubmit(child = Text("Send"))]))`; also
  `FormCheckbox`, `FormInput<T>("field", builder = ...)`.
- Tests: `form = inject<SignUpManager>()`, `form.change("email", "x")`, `~form.submit((f) => null)`,
  `form.state.errorOf("email")`.
