laurus = "tape"
version = 1

steps = 360
moments = [
    { at = 0, holds = { walk = [0.0, 1.0] } },
    { at = 98, holds = { leap = [1.0, 0.0] } },
    { at = 104, lets_go = ["leap"] },
    { at = 174, holds = { leap = [1.0, 0.0] } },
    { at = 180, lets_go = ["leap"] },
    { at = 268, holds = { leap = [1.0, 0.0] } },
    { at = 274, lets_go = ["leap"] },
]
