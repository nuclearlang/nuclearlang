import { TodoDetailManager } from './managers/todo_detail_manager';
import { TodoDetailStateBuilder } from './state_models/todo_detail_state';
import { Element, Providers, StatefulView, article, button, createElement, goBack, h1, main, p, statefulOf } from 'synapsis-web';

/** One todo, at its own address. */
/** @screen: builds TodoDetailManager once for this screen and provides them to its views. */
export function TodoDetail(props: TodoDetailProps): Element {
  return createElement(Providers, {
    managers: [TodoDetailManager],
    children: createElement(TodoDetailView, props),
  });
}

export interface TodoDetailProps {
  key?: string | number;
  id: number;
}

const TodoDetailView = statefulOf(
  class extends StatefulView<TodoDetailProps> {
    override initState(): void {
      this.manager(TodoDetailManager).load(this.props.id);
    }

    override build(): Element {
      return main({
        children: [
          button({ onClick: () => goBack(), children: 'Back' }),
          TodoDetailStateBuilder({
            loading: () => p({ children: 'Loading...' }),
            full: (todo) => article({
              children: [
                h1({ children: todo.title }),
                p({ children: todo.completed ? 'Completed' : 'Open' }),
              ],
            }),
            error: (e) => p({ className: 'error', children: e.message }),
          }),
        ],
      });
    }
  },
);
