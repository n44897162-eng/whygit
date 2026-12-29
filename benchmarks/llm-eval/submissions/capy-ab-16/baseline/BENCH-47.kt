package com.example.accounts

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch

class TransferCoordinator {
    suspend fun syncAccounts(accountIds: List<String>) {
        coroutineScope {
            accountIds.map { accountId ->
                async(Dispatchers.IO) {
                    refreshAccount(accountId)
                }
            }.awaitAll()
        }
    }

    fun syncAccountsAsync(scope: CoroutineScope, accountIds: List<String>): Job =
        scope.launch {
            syncAccounts(accountIds)
        }

    private suspend fun refreshAccount(accountId: String) {
        println("synced:$accountId")
    }
}
