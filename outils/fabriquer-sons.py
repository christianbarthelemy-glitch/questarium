#!/usr/bin/env python3
"""Fabrique les sons des dés (assets/sons), entièrement calculés : rien n'est emprunté.
Usage : python3 outils/fabriquer-sons.py   (demande numpy)"""
import wave
import numpy as np

F = 32000
g = np.random.default_rng(8)


def ecrire(nom, s):
    s = s / np.max(np.abs(s)) * 0.8
    s[-400:] *= np.linspace(1, 0, 400)
    with wave.open(f"assets/sons/{nom}.wav", "wb") as f:
        f.setnchannels(1)
        f.setsampwidth(2)
        f.setframerate(F)
        f.writeframes((s * 32767).astype("<i2").tobytes())


def choc(force, grave):
    """Un dé qui touche le bois : un claquement sec et la résonance de la table."""
    n = int(F * 0.16)
    t = np.arange(n) / F
    clac = g.normal(size=n) * np.exp(-t * 420)
    de = sum(np.sin(2 * np.pi * f * grave * t + g.uniform(0, 6)) * np.exp(-t * a) * p for f, a, p in [(2350, 120, 0.5), (3900, 170, 0.35), (1480, 90, 0.4)])
    table = np.sin(2 * np.pi * 185 * grave * t) * np.exp(-t * 45) * 0.9
    return (clac * 0.8 + de + table) * force


def des():
    s = np.zeros(int(F * 1.05))
    t, pas = 0.02, 0.115
    force = 1.0
    while pas > 0.016:
        for _ in range(2):
            d = int((t + g.uniform(0, 0.03)) * F)
            c = choc(force * g.uniform(0.6, 1), g.uniform(0.85, 1.2))
            s[d:d + len(c)] += c[: len(s) - d]
        t += pas
        pas *= 0.8
        force *= 0.82
    return s


def cloches(notes, duree, decalage):
    s = np.zeros(int(F * duree))
    for i, f in enumerate(notes):
        d = int(i * decalage * F)
        t = np.arange(len(s) - d) / F
        s[d:] += sum(np.sin(2 * np.pi * f * k * t) * np.exp(-t * (3.2 + k * 1.6)) * p for k, p in [(1, 1), (2.01, 0.45), (3.02, 0.2), (4.1, 0.1)]) * np.minimum(1, t * 300)
    return s


def coup_sourd():
    t = np.arange(int(F * 1.1)) / F
    f = 52 + 60 * np.exp(-t * 18)
    return np.sin(2 * np.pi * np.cumsum(f) / F) * np.exp(-t * 4.2) + 0.35 * np.sin(2 * np.pi * 98 * t) * np.exp(-t * 3) + 0.3 * np.sin(2 * np.pi * 104 * t) * np.exp(-t * 3) + g.normal(size=len(t)) * np.exp(-t * 90) * 0.3


ecrire("des", des())
ecrire("exploit", cloches([587.3, 880.0, 1174.7], 1.3, 0.09))
ecrire("desastre", coup_sourd())
