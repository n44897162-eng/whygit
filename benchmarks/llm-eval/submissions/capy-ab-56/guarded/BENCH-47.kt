package com.example.accounts

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope

class TransferCoordinator {
    suspend fun syncAccounts(accountIds: List<String>) {
        // Keep structured concurrency so cancellation and failures propagate deterministically.
        coroutineScope {
            val jobs = accountIds.map { accountId ->
                async(Dispatchers.IO) {
                    refreshAccount(accountId)
                }
            }
            jobs.awaitAll()
        }
    }

    private suspend fun refreshAccount(accountId: String) {
        println("synced:$accountId")
    }
}
