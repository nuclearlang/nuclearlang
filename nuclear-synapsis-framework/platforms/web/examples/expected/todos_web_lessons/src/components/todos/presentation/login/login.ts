import { TodosComponent } from '../../todos_component';
import { TodosScreen } from '../todos/todos_screen';
import { Element, StatelessView, button, createElement, goTo, h1, inject, main, statelessOf } from 'synapsis-web';

/** Where a visitor without a session is sent. */
export function Login(props: LoginProps = {}): Element {
  return createElement(LoginView, props);
}

export interface LoginProps {
  key?: string | number;
}

const LoginView = statelessOf(
  class extends StatelessView<LoginProps> {
    async enter(): Promise<void> {
      await inject(TodosComponent).signIn('ana');
      goTo(TodosScreen);
    }

    override build(): Element {
      return main({
        children: [
          h1({ children: 'Members only' }),
          button({ onClick: () => this.enter(), children: 'Enter as Ana' }),
        ],
      });
    }
  },
);
