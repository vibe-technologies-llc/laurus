module thrown;

import shared.drawn;
import shared.looking;
import shared.world;

[[vk::binding(6, 0)]] StructuredBuffer<Looking> looking;

public static const uint SIDES_OF_A_LOOK = 4;

public struct Thrown
{
    public uint instance;
    public float4 position;
    public float inside[SIDES_OF_A_LOOK];
};

public Thrown thrownOnto(uint number, uint corner)
{
    uint which = instanceDrawn(whatIsDrawnBy(number));
    Looking look = looking[lookOf(number)];
    Instance instance = instances[which];
    bool isSeenThrough = materials[instance.material].transmission > 0.0;
    float3 place = placed(instance.worldFromGrid, gridPlace(instance.corners, corner));
    float4 clip = mul(look.clipFromWorld, float4(place, 1.0));
    Thrown thrown;

    thrown.instance = which;
    thrown.position = float4(clip.xy * look.scaled + look.shifted * clip.w, clip.zw);
    thrown.inside[0] = isSeenThrough ? -1.0 : clip.w - clip.x;
    thrown.inside[1] = isSeenThrough ? -1.0 : clip.w + clip.x;
    thrown.inside[2] = isSeenThrough ? -1.0 : clip.w - clip.y;
    thrown.inside[3] = isSeenThrough ? -1.0 : clip.w + clip.y;

    return thrown;
}
