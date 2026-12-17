from __future__ import annotations

from synapsis.mcp import Mcp


class UnitsServer(Mcp):
    """Conversions of units, mounted by the calculator under the prefix "units"."""

    instructions: str = "Converts units."

    @Mcp.tool(annotations={"readOnlyHint": True})
    def km_to_miles(self, km: float) -> float:
        """Converts kilometres to miles."""
        return km * 0.621371
