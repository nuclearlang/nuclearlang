import { TodoError } from '../models/todo_error';
import { Ok, Result, SessionManager } from 'synapsis-web';

/** Starts the session of a member; the session is kept in the browser. */
export class SignIn {
  constructor(private readonly session: SessionManager) {}

  async exec(name: string): Promise<Result<TodoError, string>> {
    await this.session.start({ 'token': name, 'values': { 'member': true } });
    return Ok(name);
  }
}
