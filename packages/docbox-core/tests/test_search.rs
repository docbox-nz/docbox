use std::time::Duration;

use docbox_core::files::index_file::create_file_index;
use docbox_database::{
    DbPool,
    models::{
        document_box::DocumentBox,
        file::{CreateFile, File},
        folder::{CreateFolder, Folder},
    },
};
use docbox_database_test_supports::{test_database_container, test_tenant, test_tenant_database};
use docbox_processing::ProcessingIndexMetadata;
use docbox_search::{
    TenantSearchIndex,
    models::{DocumentPage, FileSearchRequest, SearchRequest},
};
use itertools::Itertools;
use tokio::time::Instant;
use uuid::{Uuid, uuid};

use docbox_search_test_supports::{
    database::database_search_test_harness, typesense::test_tenant_typesense_search,
};
use fake::{Fake, faker::lorem::zh_tw::Words};
use futures::{StreamExt, stream::FuturesUnordered};

const SEARCH_TEXT_CONTENT: &str = include_str!("./samples/search_text_content_target.txt");
const SEARCH_TEXT_PHRASE: &str = "Within this content there is a very specific sentence we are searching for, this is that sentence.";
const SEED_FILE_ID: Uuid = uuid!("278397ec-7f78-4a90-a4be-f4d7df6841a7");

const SEARCH_TEXT_CONTENT_2: &str = include_str!("./samples/search_text_content_target_2.txt");
const SEARCH_TEXT_PHRASE_2: &str = "Here is another piece of content I would like to match";
const SEED_FILE_ID_2: Uuid = uuid!("ceaaa68f-df24-4038-b424-db7c0fc6d98a");

async fn seed_index_data(
    db: &DbPool,
    search: &TenantSearchIndex,
    scope: &str,
    samples: usize,
) -> (DocumentBox, Folder) {
    let mut files = Vec::new();
    let mut search_data = Vec::new();

    let scope = scope.to_string();
    let document_box = DocumentBox::create(db, scope.clone()).await.unwrap();
    let root = Folder::create(
        db,
        CreateFolder {
            name: "Root".to_string(),
            document_box: scope.clone(),
            folder_id: None,
            ..Default::default()
        },
    )
    .await
    .unwrap();

    for _ in 0..samples {
        let id = Uuid::new_v4();
        let create_file = CreateFile {
            id,
            name: id.to_string(),
            folder_id: root.id,
            ..Default::default()
        };

        let mut pages = Vec::with_capacity(50);

        for i in 0..2 {
            pages.push(DocumentPage {
                page: i,
                content: Words(50..5000).fake::<Vec<String>>().join(" "),
            });
        }

        let index_metadata = ProcessingIndexMetadata { pages: Some(pages) };

        let data = create_file_index(&create_file, &scope, Some(index_metadata));
        files.push(create_file);
        search_data.push(data);
    }

    println!("generated data for seeding");

    // Insert search data in batches of 5k
    let chunks = search_data.into_iter().chunks(1000);

    let chunks = chunks.into_iter();
    let mut stream = chunks
        .map(|chunk| {
            let chunk = chunk.collect::<Vec<_>>();

            async move {
                search.add_data(chunk).await.unwrap();
                println!("stored chunk of search data");
            }
        })
        .collect::<FuturesUnordered<_>>();

    while let Some(_item) = stream.next().await {}

    println!("stored search data");

    // Create files in batches of 100
    for create in files.chunks(100) {
        let mut futures = create
            .iter()
            .map(|file| File::create(db, file.clone()))
            .collect::<FuturesUnordered<_>>();

        while let Some(result) = futures.next().await {
            result.unwrap();
        }
    }

    (document_box, root)
}

#[tokio::test]
async fn test_search() {
    let (search, tenant, pool, _db_container) = database_search_test_harness().await;
    let tenant_db = pool.get_tenant_pool(&tenant).await.unwrap();

    let scope = "test".to_string();
    let _document_box = DocumentBox::create(&tenant_db, scope.clone())
        .await
        .unwrap();
    let root = Folder::create(
        &tenant_db,
        CreateFolder {
            name: "Root".to_string(),
            document_box: scope.clone(),
            folder_id: None,
            ..Default::default()
        },
    )
    .await
    .unwrap();

    // Seed our special search content
    let create_file = CreateFile {
        id: SEED_FILE_ID,
        name: SEED_FILE_ID.to_string(),
        folder_id: root.id,
        ..Default::default()
    };

    let data = create_file_index(
        &create_file,
        &scope,
        Some(ProcessingIndexMetadata {
            pages: Some(vec![DocumentPage {
                page: 0,
                content: SEARCH_TEXT_CONTENT.to_string(),
            }]),
        }),
    );
    File::create(&tenant_db, create_file).await.unwrap();
    search.add_data(vec![data]).await.unwrap();

    // Open search requires a refresh before we can see the new data
    // we force one immediately for the test so we can see the results
    if let TenantSearchIndex::OpenSearch(search) = &search {
        search.refresh_and_wait().await.unwrap();
    }

    let results = search
        .search_index(
            &["test".to_string()],
            SearchRequest {
                query: Some(SEARCH_TEXT_PHRASE.to_string()),
                include_content: true,
                ..Default::default()
            },
            None,
        )
        .await
        .unwrap();

    assert_eq!(results.total_hits, 1);
    let results = search
        .search_index_file(
            &"test".to_string(),
            SEED_FILE_ID,
            FileSearchRequest {
                query: Some(SEARCH_TEXT_PHRASE.to_string()),
                ..Default::default()
            },
        )
        .await
        .unwrap();

    assert_eq!(results.total_hits, 1);
}

#[tokio::test]
#[ignore = "Benchmarking test for search performance"]
async fn test_search_database() {
    let (search, tenant, pool, _db_container) = database_search_test_harness().await;
    let tenant_db = pool.get_tenant_pool(&tenant).await.unwrap();

    println!("finished initialize");

    let (document_box, root) = seed_index_data(&tenant_db, &search, "test", 100).await;

    // Seed our special search content
    let create_file = CreateFile {
        id: SEED_FILE_ID,
        name: SEED_FILE_ID.to_string(),
        folder_id: root.id,
        ..Default::default()
    };

    let data = create_file_index(
        &create_file,
        &document_box.scope,
        Some(ProcessingIndexMetadata {
            pages: Some(vec![DocumentPage {
                page: 0,
                content: SEARCH_TEXT_CONTENT.to_string(),
            }]),
        }),
    );
    File::create(&tenant_db, create_file).await.unwrap();
    search.add_data(vec![data]).await.unwrap();

    // Seed our special search content
    let create_file = CreateFile {
        id: SEED_FILE_ID_2,
        name: SEED_FILE_ID_2.to_string(),
        folder_id: root.id,
        ..Default::default()
    };

    let data = create_file_index(
        &create_file,
        &document_box.scope,
        Some(ProcessingIndexMetadata {
            pages: Some(vec![DocumentPage {
                page: 0,
                content: SEARCH_TEXT_CONTENT_2.to_string(),
            }]),
        }),
    );
    File::create(&tenant_db, create_file).await.unwrap();
    search.add_data(vec![data]).await.unwrap();

    println!("finished seeding first data batch");

    seed_index_data(&tenant_db, &search, "test_other_scope", 50_000).await;

    println!("finished seeding data");

    const ITERATIONS: usize = 5;

    let mut iterations = Vec::new();

    for i in 0..ITERATIONS {
        let start = Instant::now();
        let results = search
            .search_index(
                &["test".to_string()],
                SearchRequest {
                    query: Some(SEARCH_TEXT_PHRASE.to_string()),
                    include_content: true,
                    ..Default::default()
                },
                None,
            )
            .await
            .unwrap();
        let elapsed = start.elapsed();
        iterations.push(elapsed);
        println!("finished iteration {} {}ms", i, elapsed.as_millis());
        dbg!(results);
    }

    let min_duration = iterations.iter().min().unwrap();
    let max_duration = iterations.iter().max().unwrap();
    let sum_duration: Duration = iterations.iter().sum();
    let avg_duration = sum_duration / iterations.len() as u32;

    println!(
        "FIRST: min = {}ms, max = {}ms, avg = {}ms",
        min_duration.as_millis(),
        max_duration.as_millis(),
        avg_duration.as_millis()
    );

    let mut iterations = Vec::new();

    for i in 0..ITERATIONS {
        let start = Instant::now();
        let results = search
            .search_index(
                &["test".to_string()],
                SearchRequest {
                    query: Some(SEARCH_TEXT_PHRASE_2.to_string()),
                    include_content: true,
                    ..Default::default()
                },
                None,
            )
            .await
            .unwrap();
        let elapsed = start.elapsed();
        iterations.push(elapsed);
        println!("finished iteration {} {}ms", i, elapsed.as_millis());
        dbg!(results);
    }

    let min_duration = iterations.iter().min().unwrap();
    let max_duration = iterations.iter().max().unwrap();
    let sum_duration: Duration = iterations.iter().sum();
    let avg_duration = sum_duration / iterations.len() as u32;

    println!(
        "SECOND: min = {}ms, max = {}ms, avg = {}ms",
        min_duration.as_millis(),
        max_duration.as_millis(),
        avg_duration.as_millis()
    );
}

#[tokio::test]
#[ignore = "Benchmarking test for search performance"]
async fn test_search_typesense() {
    let test_tenant = test_tenant();
    let (search, _search_container) = test_tenant_typesense_search(&test_tenant).await;
    let db_container = test_database_container().await;
    let tenant_db = test_tenant_database(&db_container).await;

    println!("finished initialize");

    let (document_box, root) = seed_index_data(&tenant_db, &search, "test", 100).await;

    // Seed our special search content
    let create_file = CreateFile {
        id: SEED_FILE_ID,
        name: SEED_FILE_ID.to_string(),
        folder_id: root.id,
        ..Default::default()
    };

    let data = create_file_index(
        &create_file,
        &document_box.scope,
        Some(ProcessingIndexMetadata {
            pages: Some(vec![DocumentPage {
                page: 0,
                content: SEARCH_TEXT_CONTENT.to_string(),
            }]),
        }),
    );
    File::create(&tenant_db, create_file).await.unwrap();
    search.add_data(vec![data]).await.unwrap();

    // Seed our special search content
    let create_file = CreateFile {
        id: SEED_FILE_ID_2,
        name: SEED_FILE_ID_2.to_string(),
        folder_id: root.id,
        ..Default::default()
    };

    let data = create_file_index(
        &create_file,
        &document_box.scope,
        Some(ProcessingIndexMetadata {
            pages: Some(vec![DocumentPage {
                page: 0,
                content: SEARCH_TEXT_CONTENT_2.to_string(),
            }]),
        }),
    );
    File::create(&tenant_db, create_file).await.unwrap();
    search.add_data(vec![data]).await.unwrap();

    println!("finished seeding first data batch");

    seed_index_data(&tenant_db, &search, "test_other_scope", 50_000).await;

    println!("finished seeding data");

    const ITERATIONS: usize = 5;

    let mut iterations = Vec::new();

    for i in 0..ITERATIONS {
        let start = Instant::now();
        let results = search
            .search_index(
                &["test".to_string()],
                SearchRequest {
                    query: Some(SEARCH_TEXT_PHRASE.to_string()),
                    include_content: true,
                    ..Default::default()
                },
                None,
            )
            .await
            .unwrap();
        let elapsed = start.elapsed();
        iterations.push(elapsed);
        println!("finished iteration {} {}ms", i, elapsed.as_millis());
        dbg!(results);
    }

    let min_duration = iterations.iter().min().unwrap();
    let max_duration = iterations.iter().max().unwrap();
    let sum_duration: Duration = iterations.iter().sum();
    let avg_duration = sum_duration / iterations.len() as u32;

    println!(
        "FIRST: min = {}ms, max = {}ms, avg = {}ms",
        min_duration.as_millis(),
        max_duration.as_millis(),
        avg_duration.as_millis()
    );

    let mut iterations = Vec::new();

    for i in 0..ITERATIONS {
        let start = Instant::now();
        let results = search
            .search_index(
                &["test".to_string()],
                SearchRequest {
                    query: Some(SEARCH_TEXT_PHRASE_2.to_string()),
                    include_content: true,
                    ..Default::default()
                },
                None,
            )
            .await
            .unwrap();
        let elapsed = start.elapsed();
        iterations.push(elapsed);
        println!("finished iteration {} {}ms", i, elapsed.as_millis());
        dbg!(results);
    }

    let min_duration = iterations.iter().min().unwrap();
    let max_duration = iterations.iter().max().unwrap();
    let sum_duration: Duration = iterations.iter().sum();
    let avg_duration = sum_duration / iterations.len() as u32;

    println!(
        "SECOND: min = {}ms, max = {}ms, avg = {}ms",
        min_duration.as_millis(),
        max_duration.as_millis(),
        avg_duration.as_millis()
    );
}
