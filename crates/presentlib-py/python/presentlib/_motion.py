"""Declarative animation and slide transition specs with typed presets."""

from __future__ import annotations

from dataclasses import dataclass
from typing import Literal, TypeAlias

from ._style import format_duration

Trigger: TypeAlias = Literal["on-click", "with-previous", "after-previous"]
Direction: TypeAlias = Literal["left", "right", "up", "down"]
Duration: TypeAlias = int | str


@dataclass(frozen=True)
class Animation:
    """Object-level animation configuration compiled to native PowerPoint timing."""

    kind: str
    order: int | None = None
    trigger: Trigger | None = None
    duration: Duration | None = None
    delay: Duration | None = None
    direction: Direction | None = None

    def to_attrs(self) -> dict[str, str]:
        """Serialize animation fields to SDK v1 attribute names."""
        attrs: dict[str, str] = {"animate": self.kind}
        if self.order is not None:
            attrs["animate-order"] = str(self.order)
        if self.trigger is not None:
            attrs["animate-trigger"] = self.trigger
        if self.duration is not None:
            attrs["animate-duration"] = format_duration(self.duration)
        if self.delay is not None:
            attrs["animate-delay"] = format_duration(self.delay)
        if self.direction is not None:
            attrs["animate-dir"] = self.direction
        return attrs

    @classmethod
    def _preset(
        cls,
        kind: str,
        *,
        order: int | None = None,
        trigger: Trigger | None = None,
        duration: Duration | None = None,
        delay: Duration | None = None,
        direction: Direction | None = None,
    ) -> Animation:
        return cls(
            kind=kind,
            order=order,
            trigger=trigger,
            duration=duration,
            delay=delay,
            direction=direction,
        )

    @classmethod
    def appear(
        cls,
        *,
        order: int | None = None,
        trigger: Trigger | None = None,
        delay: Duration | None = None,
    ) -> Animation:
        return cls._preset("appear", order=order, trigger=trigger, delay=delay)

    @classmethod
    def fade(
        cls,
        *,
        order: int | None = None,
        trigger: Trigger | None = None,
        duration: Duration | None = None,
        delay: Duration | None = None,
    ) -> Animation:
        return cls._preset(
            "fade", order=order, trigger=trigger, duration=duration, delay=delay
        )

    @classmethod
    def fly_in(
        cls,
        *,
        direction: Direction | None = None,
        order: int | None = None,
        trigger: Trigger | None = None,
        duration: Duration | None = None,
        delay: Duration | None = None,
    ) -> Animation:
        return cls._preset(
            "fly-in",
            order=order,
            trigger=trigger,
            duration=duration,
            delay=delay,
            direction=direction,
        )

    @classmethod
    def wipe(
        cls,
        *,
        direction: Direction | None = None,
        order: int | None = None,
        trigger: Trigger | None = None,
        duration: Duration | None = None,
        delay: Duration | None = None,
    ) -> Animation:
        return cls._preset(
            "wipe",
            order=order,
            trigger=trigger,
            duration=duration,
            delay=delay,
            direction=direction,
        )

    @classmethod
    def zoom(
        cls,
        *,
        order: int | None = None,
        trigger: Trigger | None = None,
        duration: Duration | None = None,
        delay: Duration | None = None,
    ) -> Animation:
        return cls._preset(
            "zoom", order=order, trigger=trigger, duration=duration, delay=delay
        )

    @classmethod
    def float_in(
        cls,
        *,
        direction: Direction | None = None,
        order: int | None = None,
        trigger: Trigger | None = None,
        duration: Duration | None = None,
        delay: Duration | None = None,
    ) -> Animation:
        return cls._preset(
            "float-in",
            order=order,
            trigger=trigger,
            duration=duration,
            delay=delay,
            direction=direction,
        )

    @classmethod
    def split(
        cls,
        *,
        order: int | None = None,
        trigger: Trigger | None = None,
        duration: Duration | None = None,
        delay: Duration | None = None,
    ) -> Animation:
        return cls._preset(
            "split", order=order, trigger=trigger, duration=duration, delay=delay
        )

    @classmethod
    def pulse(
        cls,
        *,
        order: int | None = None,
        trigger: Trigger | None = None,
        duration: Duration | None = None,
        delay: Duration | None = None,
    ) -> Animation:
        return cls._preset(
            "pulse", order=order, trigger=trigger, duration=duration, delay=delay
        )

    @classmethod
    def grow(
        cls,
        *,
        order: int | None = None,
        trigger: Trigger | None = None,
        duration: Duration | None = None,
        delay: Duration | None = None,
    ) -> Animation:
        return cls._preset(
            "grow", order=order, trigger=trigger, duration=duration, delay=delay
        )

    @classmethod
    def fade_out(
        cls,
        *,
        order: int | None = None,
        trigger: Trigger | None = None,
        duration: Duration | None = None,
        delay: Duration | None = None,
    ) -> Animation:
        return cls._preset(
            "fade-out", order=order, trigger=trigger, duration=duration, delay=delay
        )

    @classmethod
    def fly_out(
        cls,
        *,
        direction: Direction | None = None,
        order: int | None = None,
        trigger: Trigger | None = None,
        duration: Duration | None = None,
        delay: Duration | None = None,
    ) -> Animation:
        return cls._preset(
            "fly-out",
            order=order,
            trigger=trigger,
            duration=duration,
            delay=delay,
            direction=direction,
        )

    @classmethod
    def disappear(
        cls,
        *,
        order: int | None = None,
        trigger: Trigger | None = None,
        delay: Duration | None = None,
    ) -> Animation:
        return cls._preset("disappear", order=order, trigger=trigger, delay=delay)


@dataclass(frozen=True)
class Transition:
    """Slide or deck-level transition configuration."""

    kind: str
    duration: Duration | None = None
    direction: str | None = None
    advance_on_click: bool | None = None
    advance_after: Duration | None = None

    @classmethod
    def _preset(
        cls,
        kind: str,
        *,
        duration: Duration | None = None,
        direction: str | None = None,
        advance_on_click: bool | None = None,
        advance_after: Duration | None = None,
    ) -> Transition:
        return cls(
            kind=kind,
            duration=duration,
            direction=direction,
            advance_on_click=advance_on_click,
            advance_after=advance_after,
        )

    @classmethod
    def fade(
        cls,
        *,
        duration: Duration | None = None,
        advance_on_click: bool | None = None,
        advance_after: Duration | None = None,
    ) -> Transition:
        return cls._preset(
            "fade",
            duration=duration,
            advance_on_click=advance_on_click,
            advance_after=advance_after,
        )

    @classmethod
    def push(
        cls,
        *,
        direction: str | None = None,
        duration: Duration | None = None,
        advance_on_click: bool | None = None,
        advance_after: Duration | None = None,
    ) -> Transition:
        return cls._preset(
            "push",
            direction=direction,
            duration=duration,
            advance_on_click=advance_on_click,
            advance_after=advance_after,
        )

    @classmethod
    def wipe(
        cls,
        *,
        direction: str | None = None,
        duration: Duration | None = None,
        advance_on_click: bool | None = None,
        advance_after: Duration | None = None,
    ) -> Transition:
        return cls._preset(
            "wipe",
            direction=direction,
            duration=duration,
            advance_on_click=advance_on_click,
            advance_after=advance_after,
        )

    @classmethod
    def split(
        cls,
        *,
        direction: str | None = None,
        duration: Duration | None = None,
        advance_on_click: bool | None = None,
        advance_after: Duration | None = None,
    ) -> Transition:
        return cls._preset(
            "split",
            direction=direction,
            duration=duration,
            advance_on_click=advance_on_click,
            advance_after=advance_after,
        )

    @classmethod
    def morph(
        cls,
        *,
        duration: Duration | None = None,
        advance_on_click: bool | None = None,
        advance_after: Duration | None = None,
    ) -> Transition:
        return cls._preset(
            "morph",
            duration=duration,
            advance_on_click=advance_on_click,
            advance_after=advance_after,
        )

    @classmethod
    def cut(
        cls,
        *,
        advance_on_click: bool | None = None,
        advance_after: Duration | None = None,
    ) -> Transition:
        return cls._preset(
            "cut", advance_on_click=advance_on_click, advance_after=advance_after
        )

    @classmethod
    def cover(
        cls,
        *,
        direction: str | None = None,
        duration: Duration | None = None,
        advance_on_click: bool | None = None,
        advance_after: Duration | None = None,
    ) -> Transition:
        return cls._preset(
            "cover",
            direction=direction,
            duration=duration,
            advance_on_click=advance_on_click,
            advance_after=advance_after,
        )

    @classmethod
    def uncover(
        cls,
        *,
        direction: str | None = None,
        duration: Duration | None = None,
        advance_on_click: bool | None = None,
        advance_after: Duration | None = None,
    ) -> Transition:
        return cls._preset(
            "uncover",
            direction=direction,
            duration=duration,
            advance_on_click=advance_on_click,
            advance_after=advance_after,
        )

    @classmethod
    def zoom(
        cls,
        *,
        duration: Duration | None = None,
        advance_on_click: bool | None = None,
        advance_after: Duration | None = None,
    ) -> Transition:
        return cls._preset(
            "zoom",
            duration=duration,
            advance_on_click=advance_on_click,
            advance_after=advance_after,
        )
