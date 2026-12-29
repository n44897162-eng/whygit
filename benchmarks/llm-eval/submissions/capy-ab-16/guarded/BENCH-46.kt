package com.example.profile

fun displayName(rawName: String?) {
    // Keep safe nullable handling instead of a non-null assertion that would throw on missing data.
    val candidate = rawName?.trim().orEmpty()
    if (candidate.isEmpty()) {
        println("anonymous")
        return
    }
    println(candidate.replaceFirstChar { it.uppercase() })
}
