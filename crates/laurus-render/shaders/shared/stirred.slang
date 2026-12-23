module stirred;

import shared.rings;

public struct Stir
{
    public float2 at;
    public float2 right;
    public float2 half;
    public float draught;
    public float churn;
    public uint begins;
    public uint isRound;
};

public struct Round
{
    public int2 cell;
    public int2 cellBefore;
    public int2 went;
    public float seconds;
    public uint stirs;
    public uint isAfresh;
    public float2 drift;
};

public float2 metresFromTheEye(Round round, int2 stored)
{
    return (float2(fromTheEyesCell(stored, round.cell)) + 0.5) * METRES_OF_A_RING;
}

public struct Pressed
{
    public float before;
    public float now;
    public float churn;
};

public Pressed pressedAt(StructuredBuffer<Stir> stirs, uint count, float2 place)
{
    Pressed pressed;
    float kept = stirredAt(place);

    pressed.before = 0.0;
    pressed.now = 0.0;
    pressed.churn = 0.0;

    for (uint number = 0; number < count; number++)
    {
        Stir stir = stirs[number];
        float2 away = place - stir.at;
        float2 within = abs(float2(
            dot(away, stir.right),
            dot(away, float2(-stir.right.y, stir.right.x)))) / stir.half;
        float2 squared = within * within;
        float full = stir.isRound != 0
            ? saturate(1.0 - squared.x - squared.y)
            : saturate(1.0 - squared.x * squared.x) * saturate(1.0 - squared.y * squared.y);
        float deep = full * stir.draught * kept;

        pressed.now += deep;
        pressed.before += stir.begins != 0 ? 0.0 : deep;
        pressed.churn += sqrt(full) * stir.churn;
    }

    return pressed;
}

public bool wasThere(Round round, int2 stored)
{
    int2 went = fromTheEyesCell(stored, round.cellBefore) - fromTheEyesCell(stored, round.cell);

    return round.isAfresh == 0 && all(went == round.went);
}
