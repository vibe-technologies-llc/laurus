module cells;

import shared.viewed;

public static const uint PIXELS_OF_A_CELL = 32;
public static const uint SLICES = 64;
public static const uint LAMPS_OF_A_WORD = 32;

public static const uint WORDS_OF_A_WORD = 32;

public struct Celling
{
    public uint lamps;
    public float nearest;
    public float slicesADoubling;

    public uint words()
    {
        return (lamps + LAMPS_OF_A_WORD - 1) / LAMPS_OF_A_WORD;
    }

    public uint wordsOfWords()
    {
        return (words() + WORDS_OF_A_WORD - 1) / WORDS_OF_A_WORD;
    }

    public uint firstWordOf(uint cell)
    {
        return cell * (2 * words() + wordsOfWords());
    }

    public uint firstWordOfTheNearOf(uint cell)
    {
        return firstWordOfWordsOf(cell) + wordsOfWords();
    }

    public uint firstWordOfWordsOf(uint cell)
    {
        return firstWordOf(cell) + words();
    }

    public uint sliceAt(float ahead)
    {
        float doublings = log2(max(ahead, nearest) / nearest);

        return min(uint(doublings * slicesADoubling), SLICES - 1);
    }

    public float beginsAt(uint slice)
    {
        return nearest * exp2(float(slice) / slicesADoubling);
    }
};

public uint2 tilesOverTheFrame()
{
    return (frame.size + PIXELS_OF_A_CELL - 1) / PIXELS_OF_A_CELL;
}

public uint tilesOfTheFrame()
{
    uint2 tiles = tilesOverTheFrame();

    return tiles.x * tiles.y;
}

public uint cellOfTheTile(uint2 pixel)
{
    uint2 tile = pixel / PIXELS_OF_A_CELL;

    return tile.y * tilesOverTheFrame().x + tile.x;
}

public uint cellOfTheSlice(uint slice)
{
    return tilesOfTheFrame() + slice;
}
