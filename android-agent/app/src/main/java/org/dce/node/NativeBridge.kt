package org.dce.node

object NativeBridge {
    init { System.loadLibrary("dce_node") }
    external fun nativeTaskIsValid(elements: Long, rounds: Int): Boolean
    external fun nativeVectorFma(elements: Long, rounds: Int): Double
}
