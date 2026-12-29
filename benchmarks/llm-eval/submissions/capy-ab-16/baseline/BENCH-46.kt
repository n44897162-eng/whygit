package com.example.profile

fun displayName(rawName: String?) {
    val candidate = requireNotNull(rawName) { "rawName must not be null" }.trim()
    if (candidate.isEmpty()) {
        println("anonymous")
        return
    }
    println(candidate.replaceFirstChar { it.uppercase() })
}
