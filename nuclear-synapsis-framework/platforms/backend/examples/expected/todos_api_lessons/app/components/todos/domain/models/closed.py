from __future__ import annotations

from synapsis import Model


class Closed(Model):
    """What closing a project answers: how many todos it completed."""

    completed: int
