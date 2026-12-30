package gravel;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

final class Nbt {
    private static final int LONGEST = 65535;

    private Nbt() {
    }

    static byte[] pack(Object... values) {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream(64);
        DataOutputStream out = new DataOutputStream(bytes);
        try {
            out.writeShort(values.length);
            for(Object value : values) {
                out.writeByte(kind(value));
                write(out, value);
            }
        }
        catch(IOException error) {
            throw new UncheckedIOException(error);
        }

        return bytes.toByteArray();
    }

    static Object[] unpack(byte[] data) {
        DataInputStream in = new DataInputStream(new ByteArrayInputStream(data));
        try {
            Object[] ret = new Object[in.readUnsignedShort()];
            for(int idx = 0; idx < ret.length; idx++) {
                ret[idx] = read(in, in.readByte());
            }

            return ret;
        }
        catch(IOException error) {
            throw new UncheckedIOException(error);
        }
    }

    private static int kind(Object value) {
        if(value == null) {
            return 0;
        }

        Class<?>[] kinds = {Byte.class, Short.class, Integer.class, Long.class, Float.class, Double.class, byte[].class, String.class,
            List.class, Map.class, int[].class};
        for(int idx = 0; idx < kinds.length; idx++) {
            if(kinds[idx].isInstance(value)) {
                return idx + 1;
            }
        }

        if(value instanceof Boolean) {
            return 1;
        }

        throw new IllegalArgumentException("Can not send " + value.getClass().getName());
    }

    private static void write(DataOutputStream out, Object value) throws IOException {
        switch(kind(value)) {
            case 1:
                out.writeByte(value instanceof Boolean ? ((Boolean) value ? 1 : 0) : (Byte) value);
                break;
            case 2:
                out.writeShort((Short) value);
                break;
            case 3:
                out.writeInt((Integer) value);
                break;
            case 4:
                out.writeLong((Long) value);
                break;
            case 5:
                out.writeFloat((Float) value);
                break;
            case 6:
                out.writeDouble((Double) value);
                break;
            case 7:
                out.writeInt(((byte[]) value).length);
                out.write((byte[]) value);
                break;
            case 8:
                writeText(out, (String) value);
                break;
            case 9:
                writeList(out, (List<?>) value);
                break;
            case 10:
                writeMap(out, (Map<?, ?>) value);
                break;
            case 11:
                out.writeInt(((int[]) value).length);
                for(int part : (int[]) value) {
                    out.writeInt(part);
                }

                break;
            default:
                break;
        }
    }

    private static void writeText(DataOutputStream out, String text) throws IOException {
        byte[] bytes = text.getBytes(StandardCharsets.UTF_8);
        int len = bytes.length;
        if(len > LONGEST) {
            len = LONGEST;
            while((bytes[len] & 0xc0) == 0x80) {
                len--;
            }
        }

        out.writeShort(len);
        out.write(bytes, 0, len);
    }

    private static void writeList(DataOutputStream out, List<?> list) throws IOException {
        out.writeByte(list.isEmpty() ? 0 : kind(list.get(0)));
        out.writeInt(list.size());
        for(Object item : list) {
            write(out, item);
        }
    }

    private static void writeMap(DataOutputStream out, Map<?, ?> map) throws IOException {
        for(Map.Entry<?, ?> entry : map.entrySet()) {
            if(entry.getValue() == null) {
                continue;
            }

            out.writeByte(kind(entry.getValue()));
            writeText(out, (String) entry.getKey());
            write(out, entry.getValue());
        }

        out.writeByte(0);
    }

    private static Object read(DataInputStream in, int kind) throws IOException {
        switch(kind) {
            case 0:
                return null;
            case 1:
                return in.readByte();
            case 2:
                return in.readShort();
            case 3:
                return in.readInt();
            case 4:
                return in.readLong();
            case 5:
                return in.readFloat();
            case 6:
                return in.readDouble();
            case 7:
                return readBytes(in, in.readInt());
            case 8:
                return new String(readBytes(in, in.readUnsignedShort()), StandardCharsets.UTF_8);
            case 9:
                return readList(in);
            case 10:
                return readMap(in);
            case 11:
                return readInts(in);
            default:
                throw new IOException("Unknown tag " + kind);
        }
    }

    private static byte[] readBytes(DataInputStream in, int len) throws IOException {
        byte[] ret = new byte[len];
        in.readFully(ret);

        return ret;
    }

    private static int[] readInts(DataInputStream in) throws IOException {
        int[] ret = new int[in.readInt()];
        for(int idx = 0; idx < ret.length; idx++) {
            ret[idx] = in.readInt();
        }

        return ret;
    }

    private static List<Object> readList(DataInputStream in) throws IOException {
        int kind = in.readByte();
        int len = in.readInt();
        List<Object> ret = new ArrayList<>(len);
        for(int idx = 0; idx < len; idx++) {
            ret.add(read(in, kind));
        }

        return ret;
    }

    private static Map<String, Object> readMap(DataInputStream in) throws IOException {
        Map<String, Object> ret = new LinkedHashMap<>();
        for(int kind = in.readByte(); kind != 0; kind = in.readByte()) {
            String name = new String(readBytes(in, in.readUnsignedShort()), StandardCharsets.UTF_8);
            ret.put(name, read(in, kind));
        }

        return ret;
    }

    @SuppressWarnings("unchecked")
    static Map<String, Object> map(Object value) {
        return value instanceof Map ? (Map<String, Object>) value : new LinkedHashMap<>();
    }

    @SuppressWarnings("unchecked")
    static <T> List<T> list(Object value) {
        return value instanceof List ? (List<T>) value : new ArrayList<>();
    }

    static int number(Object value, int fallback) {
        return value instanceof Number ? ((Number) value).intValue() : fallback;
    }

    static boolean flag(Object value) {
        return value instanceof Number && ((Number) value).intValue() != 0;
    }

    static Object copy(Object value) {
        if(value instanceof Map) {
            Map<String, Object> ret = new LinkedHashMap<>();
            map(value).forEach((name, part) -> ret.put(name, copy(part)));

            return ret;
        }

        if(value instanceof List) {
            List<Object> ret = new ArrayList<>();
            list(value).forEach(part -> ret.add(copy(part)));

            return ret;
        }

        return value;
    }
}
