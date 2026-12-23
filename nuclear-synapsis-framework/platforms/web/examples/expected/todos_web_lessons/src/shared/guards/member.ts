import { Guard, SessionManager } from 'synapsis-web';

/** Only a member reads one todo. */
export class Member extends Guard {
  constructor(private readonly session: SessionManager) {
    super();
  }

  override canActivate(): boolean {
    return this.session.value<boolean>('member') === true;
  }
}
