"""Declarative animation and slide transition specs with typed presets."""

from __future__ import annotations

from collections.abc import Callable
from dataclasses import dataclass
from typing import ClassVar, Literal, Protocol, TypeAlias

from ._style import format_duration

Trigger: TypeAlias = Literal["on-click", "with-previous", "after-previous"]
Direction: TypeAlias = Literal["left", "right", "up", "down"]
Duration: TypeAlias = int | str


class _InstantAnimPreset(Protocol):
    def __call__(
        self,
        *,
        order: int | None = None,
        trigger: Trigger | None = None,
        delay: Duration | None = None,
    ) -> Animation: ...


class _AnimPreset(Protocol):
    def __call__(
        self,
        *,
        order: int | None = None,
        trigger: Trigger | None = None,
        duration: Duration | None = None,
        delay: Duration | None = None,
    ) -> Animation: ...


class _DirectionalAnimPreset(Protocol):
    def __call__(
        self,
        *,
        direction: Direction | None = None,
        order: int | None = None,
        trigger: Trigger | None = None,
        duration: Duration | None = None,
        delay: Duration | None = None,
    ) -> Animation: ...


class _CutTransitionPreset(Protocol):
    def __call__(
        self,
        *,
        advance_on_click: bool | None = None,
        advance_after: Duration | None = None,
    ) -> Transition: ...


class _TransitionPreset(Protocol):
    def __call__(
        self,
        *,
        duration: Duration | None = None,
        advance_on_click: bool | None = None,
        advance_after: Duration | None = None,
    ) -> Transition: ...


class _DirectionalTransitionPreset(Protocol):
    def __call__(
        self,
        *,
        direction: str | None = None,
        duration: Duration | None = None,
        advance_on_click: bool | None = None,
        advance_after: Duration | None = None,
    ) -> Transition: ...


@dataclass(frozen=True)
class Animation:
    """Object-level animation configuration compiled to native PowerPoint timing."""

    kind: str
    order: int | None = None
    trigger: Trigger | None = None
    duration: Duration | None = None
    delay: Duration | None = None
    direction: Direction | None = None

    appear: ClassVar[_InstantAnimPreset]
    disappear: ClassVar[_InstantAnimPreset]
    fade: ClassVar[_AnimPreset]
    zoom: ClassVar[_AnimPreset]
    split: ClassVar[_AnimPreset]
    pulse: ClassVar[_AnimPreset]
    grow: ClassVar[_AnimPreset]
    fade_out: ClassVar[_AnimPreset]
    fly_in: ClassVar[_DirectionalAnimPreset]
    wipe: ClassVar[_DirectionalAnimPreset]
    float_in: ClassVar[_DirectionalAnimPreset]
    fly_out: ClassVar[_DirectionalAnimPreset]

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


@dataclass(frozen=True)
class Transition:
    """Slide or deck-level transition configuration."""

    kind: str
    duration: Duration | None = None
    direction: str | None = None
    advance_on_click: bool | None = None
    advance_after: Duration | None = None

    cut: ClassVar[_CutTransitionPreset]
    fade: ClassVar[_TransitionPreset]
    morph: ClassVar[_TransitionPreset]
    zoom: ClassVar[_TransitionPreset]
    push: ClassVar[_DirectionalTransitionPreset]
    wipe: ClassVar[_DirectionalTransitionPreset]
    split: ClassVar[_DirectionalTransitionPreset]
    cover: ClassVar[_DirectionalTransitionPreset]
    uncover: ClassVar[_DirectionalTransitionPreset]


def _bind_preset(cls: type[object], kind: str, factory: Callable[..., object]) -> None:
    name = kind.replace("-", "_")
    factory.__name__ = name
    factory.__qualname__ = f"{cls.__name__}.{name}"
    factory.__doc__ = f"Create a ``{kind}`` {cls.__name__.lower()} preset."
    setattr(cls, name, staticmethod(factory))


def _anim_factory(kind: str, *, variant: str) -> Callable[..., Animation]:
    if variant == "instant":

        def _preset(
            *,
            order: int | None = None,
            trigger: Trigger | None = None,
            delay: Duration | None = None,
        ) -> Animation:
            return Animation(kind=kind, order=order, trigger=trigger, delay=delay)

        return _preset
    if variant == "directional":

        def _preset_dir(
            *,
            direction: Direction | None = None,
            order: int | None = None,
            trigger: Trigger | None = None,
            duration: Duration | None = None,
            delay: Duration | None = None,
        ) -> Animation:
            return Animation(
                kind=kind,
                order=order,
                trigger=trigger,
                duration=duration,
                delay=delay,
                direction=direction,
            )

        return _preset_dir

    def _preset_timed(
        *,
        order: int | None = None,
        trigger: Trigger | None = None,
        duration: Duration | None = None,
        delay: Duration | None = None,
    ) -> Animation:
        return Animation(
            kind=kind, order=order, trigger=trigger, duration=duration, delay=delay
        )

    return _preset_timed


def _transition_factory(kind: str, *, variant: str) -> Callable[..., Transition]:
    if variant == "cut":

        def _preset(
            *,
            advance_on_click: bool | None = None,
            advance_after: Duration | None = None,
        ) -> Transition:
            return Transition(
                kind=kind,
                advance_on_click=advance_on_click,
                advance_after=advance_after,
            )

        return _preset
    if variant == "directional":

        def _preset_dir(
            *,
            direction: str | None = None,
            duration: Duration | None = None,
            advance_on_click: bool | None = None,
            advance_after: Duration | None = None,
        ) -> Transition:
            return Transition(
                kind=kind,
                direction=direction,
                duration=duration,
                advance_on_click=advance_on_click,
                advance_after=advance_after,
            )

        return _preset_dir

    def _preset_timed(
        *,
        duration: Duration | None = None,
        advance_on_click: bool | None = None,
        advance_after: Duration | None = None,
    ) -> Transition:
        return Transition(
            kind=kind,
            duration=duration,
            advance_on_click=advance_on_click,
            advance_after=advance_after,
        )

    return _preset_timed


_ANIM_PRESETS: tuple[tuple[str, tuple[str, ...]], ...] = (
    ("instant", ("appear", "disappear")),
    ("timed", ("fade", "zoom", "split", "pulse", "grow", "fade-out")),
    ("directional", ("fly-in", "wipe", "float-in", "fly-out")),
)
for _variant, _kinds in _ANIM_PRESETS:
    for _kind in _kinds:
        _bind_preset(Animation, _kind, _anim_factory(_kind, variant=_variant))

_TRANSITION_PRESETS: tuple[tuple[str, tuple[str, ...]], ...] = (
    ("cut", ("cut",)),
    ("timed", ("fade", "morph", "zoom")),
    ("directional", ("push", "wipe", "split", "cover", "uncover")),
)
for _variant, _kinds in _TRANSITION_PRESETS:
    for _kind in _kinds:
        _bind_preset(Transition, _kind, _transition_factory(_kind, variant=_variant))
