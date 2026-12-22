use crate::config::Pipeline;

pub fn validate_dependencies(pipeline: &Pipeline) -> Result<(), String> {
    for (name, job) in &pipeline.jobs {
        for dependency in &job.needs {
            if !pipeline.jobs.contains_key(dependency) {
                return Err(format!("job '{name}' needs unknown job '{dependency}'"));
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::parse;

    #[test]
    fn rejects_unknown_dependency() {
        let pipeline = parse("jobs: {build: {needs: [test]}}").unwrap();
        let error = validate_dependencies(&pipeline).unwrap_err();

        assert_eq!(error, "job 'build' needs unknown job 'test'");
    }
}
